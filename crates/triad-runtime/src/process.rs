//! Running [`Process`] blocks: read the log, ask each process what to send, execute it.
//!
//! A process is pure ([`Process::react`]). [`ProcessRunner`] is the loop around it that owns
//! the store: it reads [`LogRecord`]s after a checkpoint, executes every [`CommandIntent`]
//! with an idempotency key, and moves the checkpoint only past records whose commands were
//! all answered.
//!
//! Every outcome falls in one of three groups:
//!
//! * **Answered.** The command ran, or the aggregate refused it with a domain error or an
//!   invariant. A refusal is an answer: the process asked and the aggregate said no.
//! * **Try again later.** A version conflict that is still there after the retry policy, or a
//!   store failure. The step stops, the checkpoint stays before that record, and
//!   [`ProcessRunner::step`] returns [`ProcessError`]. The next step sends the record's
//!   commands again; their idempotency keys make the ones that already ran a no-op.
//! * **Wiring bug.** No route for the aggregate, an id or command that does not decode, an
//!   undeclared event or error, a panic, corrupt data, or a reused key. Retrying cannot fix
//!   these, so the intent is logged at `error`, listed in [`ProcessStep::skipped`], and the
//!   step goes on. An event a process reacts to but cannot decode (after the declared
//!   upcasters) is logged the same way and listed in [`ProcessStep::undecodable`].

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::str::FromStr;
use std::sync::Arc;

use triad_core::blocks::{CommandIntent, Process};
use triad_core::{Aggregate, Ctx};

use crate::runtime::{ExecError, ExecuteOptions, RetryPolicy, Runtime};
use crate::store::{LogRecord, Store, StoreError};

/// Records read per [`ProcessRunner::step`] unless [`ProcessRunner::batch`] says otherwise.
pub const DEFAULT_PROCESS_BATCH: u32 = 200;

/// How one intent ended, as a route reports it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntentOutcome {
    /// The command ran (or its idempotency key replayed an earlier run).
    Ran,
    /// The aggregate refused the command with this code (a domain error or an invariant).
    Refused(String),
}

/// Why an intent was not answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IntentFailure {
    /// Worth trying again later: a conflict after retries, or a store failure.
    Retry {
        /// `triad.conflict` or `triad.store_unavailable`.
        code: &'static str,
        /// Detail for the log.
        message: String,
    },
    /// Trying again cannot help. The intent is skipped and reported.
    Skip {
        /// A `triad.*` code, or `triad.process.*` for a failure before the runtime ran.
        code: &'static str,
        /// Detail for the log.
        message: String,
    },
}

/// An intent the runner skipped because it can never succeed as written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedIntent {
    /// Process that sent it.
    pub process: &'static str,
    /// Log position of the event that caused it.
    pub position: u64,
    /// Target aggregate.
    pub aggregate: &'static str,
    /// Target stream.
    pub id: String,
    /// Command wire name.
    pub command: String,
    /// Why (`triad.process.unrouted`, `triad.process.bad_command`, `triad.internal`, …).
    pub code: &'static str,
    /// Detail.
    pub message: String,
}

/// An event a process reacts to, whose payload did not decode into that process's event type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndecodableEvent {
    /// The process that could not read it.
    pub process: &'static str,
    /// Log position.
    pub position: u64,
    /// Aggregate name.
    pub aggregate: String,
    /// Event variant.
    pub event_type: String,
    /// The decode error.
    pub message: String,
}

/// What one [`ProcessRunner::step`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ProcessStep {
    /// Log records read and passed.
    pub read: usize,
    /// Commands that ran.
    pub ran: usize,
    /// Commands the aggregate refused.
    pub refused: usize,
    /// Commands that can never run as written.
    pub skipped: Vec<SkippedIntent>,
    /// Events a process reacts to but could not decode.
    pub undecodable: Vec<UndecodableEvent>,
    /// The checkpoint after this step.
    pub position: u64,
}

/// A step that stopped before the end of its batch. The checkpoint is before `position`.
#[derive(Debug, thiserror::Error)]
pub enum ProcessError {
    /// Reading the log or writing the checkpoint failed.
    #[error("process runner store error: {0}")]
    Store(#[from] StoreError),
    /// A command could not be answered now. The record is read again on the next step.
    #[error(
        "process `{}` could not send {} to {} {} (event at {}): {}: {}",
        .0.process, .0.command, .0.aggregate, .0.id, .0.position, .0.code, .0.message
    )]
    Retry(Box<StoppedIntent>),
}

/// The intent that stopped a step, in [`ProcessError::Retry`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoppedIntent {
    /// Process that sent it.
    pub process: &'static str,
    /// Log position of the cause; the checkpoint stays before it.
    pub position: u64,
    /// Target aggregate.
    pub aggregate: &'static str,
    /// Target stream.
    pub id: String,
    /// Command wire name.
    pub command: String,
    /// `triad.conflict` or `triad.store_unavailable`.
    pub code: &'static str,
    /// Detail.
    pub message: String,
}

type RouteFuture<'a> =
    Pin<Box<dyn Future<Output = Result<IntentOutcome, IntentFailure>> + Send + 'a>>;
type Route<S> = Arc<
    dyn for<'a> Fn(&'a Runtime<S>, &'a CommandIntent, Ctx, ExecuteOptions) -> RouteFuture<'a>
        + Send
        + Sync,
>;
type ContextFn = Arc<dyn Fn(&mut Ctx, &'static str, &LogRecord) + Send + Sync>;

/// Runs [`Process`] blocks against a [`Runtime`].
///
/// ```ignore
/// let runner = ProcessRunner::new("shop.processes", shop::processes::all())
///     .route::<Order>()
///     .route::<Payment>();
/// let step = runner.step(&runtime, &now_ms).await?;
/// ```
///
/// One process should run a given checkpoint at a time. With two, each command still carries
/// its idempotency key and the checkpoint only moves forward, but they repeat work, and a
/// command the aggregate refused (refusals are not cached under the key) is decided again.
pub struct ProcessRunner<S> {
    checkpoint: String,
    processes: Vec<Process>,
    routes: HashMap<&'static str, Route<S>>,
    batch: u32,
    retry: RetryPolicy,
    context: Option<ContextFn>,
}

impl<S> std::fmt::Debug for ProcessRunner<S> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut routes: Vec<_> = self.routes.keys().copied().collect();
        routes.sort_unstable();
        formatter
            .debug_struct("ProcessRunner")
            .field("checkpoint", &self.checkpoint)
            .field("processes", &self.processes)
            .field("routes", &routes)
            .field("batch", &self.batch)
            .field("retry", &self.retry)
            .finish_non_exhaustive()
    }
}

impl<S: Store + 'static> ProcessRunner<S> {
    /// A runner for `processes` that keeps its place in the checkpoint named `checkpoint`.
    ///
    /// Add a [`route`](Self::route) for every aggregate the processes send to.
    #[must_use]
    pub fn new(checkpoint: impl Into<String>, processes: Vec<Process>) -> Self {
        Self {
            checkpoint: checkpoint.into(),
            processes,
            routes: HashMap::new(),
            batch: DEFAULT_PROCESS_BATCH,
            retry: RetryPolicy::default(),
            context: None,
        }
    }

    /// Lets the processes send commands to aggregate `A`.
    #[must_use]
    pub fn route<A: Aggregate>(mut self) -> Self {
        let route: Route<S> = Arc::new(|runtime, intent, ctx, options| {
            Box::pin(execute_intent::<A, S>(runtime, intent, ctx, options))
        });
        self.routes.insert(A::NAME, route);
        self
    }

    /// Records read per step.
    #[must_use]
    pub fn batch(mut self, batch: u32) -> Self {
        self.batch = batch.max(1);
        self
    }

    /// How a version conflict is retried before the step gives up and tries the record later.
    #[must_use]
    pub fn retry(mut self, policy: RetryPolicy) -> Self {
        self.retry = policy;
        self
    }

    /// Adjusts the [`Ctx`] of every command after the runner fills it.
    ///
    /// The runner sets the clock, `actor` to `process:{name}`, `tenant` from the cause,
    /// `correlation_id` from the cause, `causation_id` to the cause's event id, and
    /// `aggregate_id` to the target.
    #[must_use]
    pub fn context<F>(mut self, adjust: F) -> Self
    where
        F: Fn(&mut Ctx, &'static str, &LogRecord) + Send + Sync + 'static,
    {
        self.context = Some(Arc::new(adjust));
        self
    }

    /// The checkpoint name.
    #[must_use]
    pub fn checkpoint(&self) -> &str {
        &self.checkpoint
    }

    /// The processes this runner drives.
    #[must_use]
    pub fn processes(&self) -> &[Process] {
        &self.processes
    }

    /// Reads up to one batch after the checkpoint and sends what the processes ask for.
    ///
    /// `clock` stamps each command. The idempotency key of an intent is
    /// `{process}:{event id}:{index}`, so a record read twice sends each command once.
    ///
    /// # Errors
    /// [`ProcessError::Store`] when the log or the checkpoint cannot be read or written, and
    /// [`ProcessError::Retry`] when a command cannot be answered now. Either way the
    /// checkpoint is after the last record whose commands were all answered.
    pub async fn step(
        &self,
        runtime: &Runtime<S>,
        clock: &(dyn Fn() -> i64 + Send + Sync),
    ) -> Result<ProcessStep, ProcessError> {
        let store = runtime.store();
        let start = store.read_checkpoint(&self.checkpoint).await?;
        let records = store.read_all(start, self.batch).await?;
        let mut report = ProcessStep {
            position: start,
            ..ProcessStep::default()
        };
        for record in &records {
            if let Err(error) = self.handle(runtime, record, clock, &mut report).await {
                if report.position != start {
                    self.advance(store, report.position).await?;
                }
                return Err(error);
            }
            report.position = record.position;
            report.read += 1;
        }
        if report.position != start {
            self.advance(store, report.position).await?;
        }
        Ok(report)
    }

    /// Moves the checkpoint forward to `position`, never back: a slower runner on the same
    /// checkpoint must not make a faster one's records run again.
    async fn advance(&self, store: &S, position: u64) -> Result<(), StoreError> {
        if store.read_checkpoint(&self.checkpoint).await? < position {
            store.write_checkpoint(&self.checkpoint, position).await?;
        }
        Ok(())
    }

    /// Steps until a step reads nothing.
    ///
    /// # Errors
    /// The first failed step, as [`step`](Self::step).
    pub async fn catch_up(
        &self,
        runtime: &Runtime<S>,
        clock: &(dyn Fn() -> i64 + Send + Sync),
    ) -> Result<ProcessStep, ProcessError> {
        let mut total = ProcessStep::default();
        loop {
            let step = self.step(runtime, clock).await?;
            total.position = step.position;
            if step.read == 0 {
                return Ok(total);
            }
            total.read += step.read;
            total.ran += step.ran;
            total.refused += step.refused;
            total.skipped.extend(step.skipped);
            total.undecodable.extend(step.undecodable);
        }
    }

    async fn handle(
        &self,
        runtime: &Runtime<S>,
        record: &LogRecord,
        clock: &(dyn Fn() -> i64 + Send + Sync),
        report: &mut ProcessStep,
    ) -> Result<(), ProcessError> {
        // Upcast first, as projections and `drive_policy` do. A failed chain falls back to the
        // payload as stored; a process that still cannot read it reports it below.
        let payload = runtime
            .current_payload(record)
            .unwrap_or_else(|_| record.payload.clone());
        for process in &self.processes {
            let intents = match process.try_react(&record.aggregate, &record.stream_id, &payload) {
                Ok(intents) => intents,
                Err(message) => {
                    tracing::error!(
                        process = process.name(),
                        position = record.position,
                        aggregate = %record.aggregate,
                        event_type = %record.event_type,
                        %message,
                        "process could not decode an event it reacts to"
                    );
                    report.undecodable.push(UndecodableEvent {
                        process: process.name(),
                        position: record.position,
                        aggregate: record.aggregate.clone(),
                        event_type: record.event_type.clone(),
                        message,
                    });
                    continue;
                }
            };
            for (index, intent) in intents.into_iter().enumerate() {
                let name = process.name();
                let ctx = self.ctx_for(name, record, &intent, clock());
                let options = ExecuteOptions {
                    expected_version: None,
                    retry: Some(self.retry.clone()),
                    idempotency_key: Some(format!("{name}:{}:{index}", record.event_id)),
                };
                let outcome = match self.routes.get(intent.aggregate) {
                    Some(route) => route(runtime, &intent, ctx, options).await,
                    None => Err(IntentFailure::Skip {
                        code: "triad.process.unrouted",
                        message: format!(
                            "no route for aggregate `{}`; add .route::<{}>() to the runner",
                            intent.aggregate, intent.aggregate
                        ),
                    }),
                };
                let command = intent.command_name();
                match outcome {
                    Ok(IntentOutcome::Ran) => report.ran += 1,
                    Ok(IntentOutcome::Refused(code)) => {
                        tracing::info!(
                            process = name,
                            aggregate = intent.aggregate,
                            id = %intent.id,
                            %command,
                            %code,
                            "process command refused"
                        );
                        report.refused += 1;
                    }
                    Err(IntentFailure::Skip { code, message }) => {
                        tracing::error!(
                            process = name,
                            position = record.position,
                            aggregate = intent.aggregate,
                            id = %intent.id,
                            %command,
                            code,
                            %message,
                            "process command skipped; it cannot run as written"
                        );
                        report.skipped.push(SkippedIntent {
                            process: name,
                            position: record.position,
                            aggregate: intent.aggregate,
                            id: intent.id,
                            command,
                            code,
                            message,
                        });
                    }
                    Err(IntentFailure::Retry { code, message }) => {
                        return Err(ProcessError::Retry(Box::new(StoppedIntent {
                            process: name,
                            position: record.position,
                            aggregate: intent.aggregate,
                            id: intent.id,
                            command,
                            code,
                            message,
                        })));
                    }
                }
            }
        }
        Ok(())
    }

    fn ctx_for(
        &self,
        process: &'static str,
        cause: &LogRecord,
        intent: &CommandIntent,
        now_ms: i64,
    ) -> Ctx {
        let mut ctx = Ctx::new(now_ms);
        ctx.actor = Some(format!("process:{process}"));
        ctx.tenant.clone_from(&cause.meta.tenant);
        ctx.correlation_id.clone_from(&cause.meta.correlation_id);
        ctx.causation_id = Some(cause.event_id.clone());
        ctx.aggregate_id = Some(intent.id.clone());
        if let Some(adjust) = &self.context {
            adjust(&mut ctx, process, cause);
        }
        ctx
    }
}

async fn execute_intent<A: Aggregate, S: Store + 'static>(
    runtime: &Runtime<S>,
    intent: &CommandIntent,
    ctx: Ctx,
    options: ExecuteOptions,
) -> Result<IntentOutcome, IntentFailure> {
    let id = A::Id::from_str(&intent.id).map_err(|error| IntentFailure::Skip {
        code: "triad.process.bad_id",
        message: format!("`{}` is not a {} id: {error}", intent.id, A::NAME),
    })?;
    let command: A::Command =
        serde_json::from_value(intent.command.clone()).map_err(|error| IntentFailure::Skip {
            code: "triad.process.bad_command",
            message: format!("not a {} command: {error}", A::NAME),
        })?;
    match runtime
        .execute_with::<A>(&id, &command, &ctx, options)
        .await
    {
        Ok(_) => Ok(IntentOutcome::Ran),
        Err(error) => classify(&error),
    }
}

fn classify<E: triad_core::DomainError>(
    error: &ExecError<E>,
) -> Result<IntentOutcome, IntentFailure> {
    let code = error.code();
    match error {
        ExecError::Domain(_) | ExecError::InvariantViolated(_) => {
            Ok(IntentOutcome::Refused(code.to_owned()))
        }
        ExecError::Conflict | ExecError::Store(_) => Err(IntentFailure::Retry {
            code,
            message: error.to_string(),
        }),
        ExecError::Unregistered(_)
        | ExecError::UndeclaredBehaviour(_)
        | ExecError::Corrupt(_)
        | ExecError::Panicked(_)
        | ExecError::IdempotencyMismatch => Err(IntentFailure::Skip {
            code,
            message: error.to_string(),
        }),
    }
}
