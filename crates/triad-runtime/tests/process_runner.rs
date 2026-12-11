//! `ProcessRunner`: retries conflicts, keeps its place on a store failure, reports refusals
//! and wiring bugs, and sends each command once.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::time::Duration;

use bank::{Account, AccountCommand, Deposited};
use serde_json::{Value, json};
use triad_core::Ctx;
use triad_core::blocks::{CommandIntent, Process, process};
use triad_runtime::{
    ApplyOutcome, CachedCommand, EnrichedEvent, EventWrite, IdempotencyWrite, LogRecord,
    MemoryStore, NewEvent, OutboxMessage, ProcessError, ProcessRunner, RetryPolicy, Runtime, Store,
    StoreError, StoredEvent,
};

const CHECKPOINT: &str = "test.processes";

/// A [`MemoryStore`] whose idempotent appends (the ones the runner makes) can be told to fail.
#[derive(Default)]
struct Switch {
    inner: MemoryStore,
    conflicts: AtomicU32,
    broken: AtomicBool,
}

impl Store for Switch {
    async fn load_events(&self, aggregate: &str, id: &str) -> Result<Vec<StoredEvent>, StoreError> {
        self.inner.load_events(aggregate, id).await
    }
    async fn append_events(
        &self,
        aggregate: &str,
        id: &str,
        expected_version: u64,
        events: &[NewEvent],
    ) -> Result<u64, StoreError> {
        self.inner
            .append_events(aggregate, id, expected_version, events)
            .await
    }
    async fn append_writes(
        &self,
        aggregate: &str,
        id: &str,
        expected_version: u64,
        events: &[EventWrite],
    ) -> Result<u64, StoreError> {
        self.inner
            .append_writes(aggregate, id, expected_version, events)
            .await
    }
    async fn load_state(
        &self,
        aggregate: &str,
        id: &str,
    ) -> Result<Option<(u64, Value)>, StoreError> {
        self.inner.load_state(aggregate, id).await
    }
    async fn save_state(
        &self,
        aggregate: &str,
        id: &str,
        expected_version: u64,
        state: &Value,
        events: &[NewEvent],
    ) -> Result<u64, StoreError> {
        self.inner
            .save_state(aggregate, id, expected_version, state, events)
            .await
    }
    async fn pending_outbox(&self, limit: u32) -> Result<Vec<OutboxMessage>, StoreError> {
        self.inner.pending_outbox(limit).await
    }
    async fn mark_published(&self, ids: &[i64]) -> Result<(), StoreError> {
        self.inner.mark_published(ids).await
    }
    async fn load_enriched(
        &self,
        aggregate: &str,
        id: &str,
    ) -> Result<Vec<EnrichedEvent>, StoreError> {
        self.inner.load_enriched(aggregate, id).await
    }
    async fn load_enriched_after(
        &self,
        aggregate: &str,
        id: &str,
        after_version: u64,
    ) -> Result<Vec<EnrichedEvent>, StoreError> {
        self.inner
            .load_enriched_after(aggregate, id, after_version)
            .await
    }
    async fn read_all(
        &self,
        after_position: u64,
        limit: u32,
    ) -> Result<Vec<LogRecord>, StoreError> {
        self.inner.read_all(after_position, limit).await
    }
    async fn stream_version(&self, aggregate: &str, id: &str) -> Result<u64, StoreError> {
        self.inner.stream_version(aggregate, id).await
    }
    async fn read_checkpoint(&self, name: &str) -> Result<u64, StoreError> {
        self.inner.read_checkpoint(name).await
    }
    async fn write_checkpoint(&self, name: &str, position: u64) -> Result<(), StoreError> {
        self.inner.write_checkpoint(name, position).await
    }
    async fn log_head(&self) -> Result<u64, StoreError> {
        self.inner.log_head().await
    }
    async fn lookup_idempotency(
        &self,
        aggregate: &str,
        id: &str,
        key: &str,
    ) -> Result<Option<CachedCommand>, StoreError> {
        self.inner.lookup_idempotency(aggregate, id, key).await
    }
    async fn append_idempotent(
        &self,
        aggregate: &str,
        id: &str,
        expected_version: u64,
        events: &[EventWrite],
        idempotency: &IdempotencyWrite,
    ) -> Result<ApplyOutcome, StoreError> {
        if self.broken.load(Ordering::SeqCst) {
            return Err(StoreError::Backend("database is down".into()));
        }
        // The tests run one command at a time, so a load and a store are enough.
        let conflicts = self.conflicts.load(Ordering::SeqCst);
        if conflicts > 0 {
            self.conflicts.store(conflicts - 1, Ordering::SeqCst);
            return Err(StoreError::Conflict {
                expected: expected_version,
            });
        }
        self.inner
            .append_idempotent(aggregate, id, expected_version, events, idempotency)
            .await
    }
    async fn remember_idempotency(
        &self,
        aggregate: &str,
        id: &str,
        cached: &CachedCommand,
    ) -> Result<ApplyOutcome, StoreError> {
        self.inner.remember_idempotency(aggregate, id, cached).await
    }
}

/// Every deposit into `X` is copied into `X-mirror`.
fn mirror() -> Process {
    process("mirror").on::<Deposited, _>(|deposited, ctx| {
        if ctx.stream_id().ends_with("-mirror") {
            return Vec::new();
        }
        vec![CommandIntent {
            aggregate: "Account",
            id: format!("{}-mirror", ctx.stream_id()),
            command: json!({ "Deposit": { "amount_cents": deposited.amount_cents } }),
        }]
    })
}

fn quick_retry(attempts: u32) -> RetryPolicy {
    RetryPolicy {
        attempts,
        initial_delay: Duration::from_millis(1),
        max_delay: Duration::from_millis(1),
    }
}

fn runner() -> ProcessRunner<Switch> {
    ProcessRunner::new(CHECKPOINT, vec![mirror()])
        .route::<Account>()
        .retry(quick_retry(3))
}

async fn run(runtime: &Runtime<Switch>, id: &str, command: AccountCommand) {
    runtime
        .execute::<Account>(&id.to_owned(), &command, &Ctx::new(1))
        .await
        .expect("setup command");
}

fn open() -> AccountCommand {
    AccountCommand::Open(bank::Open {
        owner: "ada".into(),
        overdraft_limit_cents: 0,
    })
}

fn deposit(cents: u64) -> AccountCommand {
    AccountCommand::Deposit(bank::Deposit {
        amount_cents: std::num::NonZeroU64::new(cents).unwrap(),
    })
}

/// `a` and `a-mirror` are open, and `a` has one deposit of 5.
async fn with_one_deposit() -> Runtime<Switch> {
    let runtime = Runtime::new(&bank::app(), Switch::default());
    run(&runtime, "a", open()).await;
    run(&runtime, "a-mirror", open()).await;
    run(&runtime, "a", deposit(5)).await;
    runtime
}

async fn mirror_balance(runtime: &Runtime<Switch>) -> i64 {
    runtime
        .load::<Account>(&"a-mirror".to_owned())
        .await
        .unwrap()
        .state
        .balance_cents
}

#[tokio::test]
async fn a_conflict_is_retried_and_the_command_runs_once() {
    let runtime = with_one_deposit().await;
    runtime.store().conflicts.store(1, Ordering::SeqCst);

    let step = runner().step(&runtime, &|| 2).await.expect("step");

    assert_eq!((step.read, step.ran, step.refused), (3, 1, 0));
    assert!(step.skipped.is_empty());
    assert_eq!(mirror_balance(&runtime).await, 5);
    // The mirror's own deposit is at position 4, after this batch.
    assert_eq!(step.position, 3);
    assert_eq!(
        runtime.store().read_checkpoint(CHECKPOINT).await.unwrap(),
        3
    );
}

#[tokio::test]
async fn a_conflict_that_outlasts_the_retries_keeps_the_record_for_later() {
    let runtime = with_one_deposit().await;
    runtime.store().conflicts.store(10, Ordering::SeqCst);

    let error = runner().step(&runtime, &|| 2).await.unwrap_err();

    let ProcessError::Retry(stopped) = error else {
        panic!("expected a retry, got {error:?}");
    };
    let (code, position) = (stopped.code, stopped.position);
    assert_eq!(code, "triad.conflict");
    // The two Opened records had nothing to send, so the checkpoint moved up to the deposit.
    assert_eq!(
        runtime.store().read_checkpoint(CHECKPOINT).await.unwrap(),
        position - 1
    );
    assert_eq!(mirror_balance(&runtime).await, 0);

    runtime.store().conflicts.store(0, Ordering::SeqCst);
    let step = runner().step(&runtime, &|| 3).await.expect("second step");
    assert_eq!(step.ran, 1);
    assert_eq!(mirror_balance(&runtime).await, 5);
}

#[tokio::test]
async fn a_store_failure_leaves_the_checkpoint_before_the_record() {
    let runtime = with_one_deposit().await;
    runtime.store().broken.store(true, Ordering::SeqCst);

    let error = runner().step(&runtime, &|| 2).await.unwrap_err();
    let ProcessError::Retry(stopped) = error else {
        panic!("expected a retry, got {error:?}");
    };
    let (code, position) = (stopped.code, stopped.position);
    assert_eq!(code, "triad.store_unavailable");
    let checkpoint = runtime.store().read_checkpoint(CHECKPOINT).await.unwrap();
    assert!(
        checkpoint < position,
        "{checkpoint} must stay before {position}"
    );

    runtime.store().broken.store(false, Ordering::SeqCst);
    let step = runner().step(&runtime, &|| 3).await.expect("recovered");
    assert_eq!(step.ran, 1);
    assert_eq!(mirror_balance(&runtime).await, 5);

    // Reading the same record again (a lost checkpoint) does not deposit twice.
    runtime
        .store()
        .write_checkpoint(CHECKPOINT, checkpoint)
        .await
        .unwrap();
    runner().step(&runtime, &|| 4).await.expect("replay");
    assert_eq!(mirror_balance(&runtime).await, 5);
}

#[tokio::test]
async fn a_refusal_is_an_answer_and_the_checkpoint_moves_on() {
    let runtime = Runtime::new(&bank::app(), Switch::default());
    run(&runtime, "a", open()).await;
    run(&runtime, "a", deposit(5)).await; // a-mirror was never opened

    let step = runner().step(&runtime, &|| 2).await.expect("step");

    assert_eq!((step.ran, step.refused), (0, 1));
    assert_eq!(
        runtime.store().read_checkpoint(CHECKPOINT).await.unwrap(),
        runtime.store().log_head().await.unwrap()
    );
}

#[tokio::test]
async fn an_unrouted_aggregate_is_skipped_and_reported() {
    let runtime = with_one_deposit().await;
    let runner = ProcessRunner::<Switch>::new(CHECKPOINT, vec![mirror()]);

    let step = runner.step(&runtime, &|| 2).await.expect("step");

    assert_eq!(step.ran, 0);
    assert_eq!(step.skipped.len(), 1);
    assert_eq!(step.skipped[0].code, "triad.process.unrouted");
    assert_eq!(step.skipped[0].command, "Deposit");
    assert_eq!(mirror_balance(&runtime).await, 0);
    assert_eq!(
        runtime.store().read_checkpoint(CHECKPOINT).await.unwrap(),
        3
    );
}

#[tokio::test]
async fn the_command_carries_the_cause() {
    let runtime = with_one_deposit().await;
    let runner = runner().context(|ctx, process, _cause| {
        ctx.tenant = Some(format!("tenant-of-{process}"));
    });

    runner.catch_up(&runtime, &|| 7).await.expect("catch up");

    let records = runtime.store().read_all(0, 100).await.unwrap();
    let cause = &records[2];
    let effect = records.last().unwrap();
    assert_eq!(effect.stream_id, "a-mirror");
    assert_eq!(effect.meta.actor.as_deref(), Some("process:mirror"));
    assert_eq!(effect.meta.tenant.as_deref(), Some("tenant-of-mirror"));
    assert_eq!(
        effect.meta.causation_id.as_deref(),
        Some(cause.event_id.as_str())
    );
}

/// Sends a command body that is not an `Account` command.
fn garbled() -> Process {
    process("garbled").on::<Deposited, _>(|_deposited, ctx| {
        vec![CommandIntent {
            aggregate: "Account",
            id: ctx.stream_id().to_owned(),
            command: json!({ "Deposit": { "amount_cents": "lots" } }),
        }]
    })
}

#[tokio::test]
async fn a_command_that_does_not_decode_is_skipped_and_the_step_goes_on() {
    let runtime = with_one_deposit().await;
    let runner = ProcessRunner::<Switch>::new(CHECKPOINT, vec![garbled(), mirror()])
        .route::<Account>()
        .retry(quick_retry(3));

    let step = runner.step(&runtime, &|| 2).await.expect("step");

    assert_eq!(step.skipped.len(), 1);
    assert_eq!(step.skipped[0].code, "triad.process.bad_command");
    assert_eq!(step.ran, 1, "the other process still ran");
    assert_eq!(
        runtime.store().read_checkpoint(CHECKPOINT).await.unwrap(),
        3
    );
}

#[tokio::test]
async fn an_event_a_process_cannot_decode_is_reported() {
    let runtime = Runtime::new(&bank::app(), Switch::default());
    run(&runtime, "a", open()).await;
    // A `Deposited` whose stored shape no longer matches the event type.
    runtime
        .store()
        .append_events(
            "Account",
            "a",
            1,
            &[NewEvent {
                event_type: "Deposited".into(),
                payload: json!({ "Deposited": { "amount_cents": "five" } }),
            }],
        )
        .await
        .unwrap();

    let step = runner().step(&runtime, &|| 2).await.expect("step");

    assert_eq!(step.undecodable.len(), 1);
    assert_eq!(step.undecodable[0].process, "mirror");
    assert_eq!(step.undecodable[0].event_type, "Deposited");
    assert_eq!(step.ran, 0);
}

#[tokio::test]
async fn the_checkpoint_never_moves_back() {
    let runtime = with_one_deposit().await;
    runner().catch_up(&runtime, &|| 2).await.expect("catch up");
    let ahead = runtime.store().log_head().await.unwrap();
    runtime
        .store()
        .write_checkpoint(CHECKPOINT, ahead + 10)
        .await
        .unwrap();

    // A slower runner that read from an older position must not pull the cursor back.
    let step = runner().step(&runtime, &|| 3).await.expect("step");

    assert_eq!(step.read, 0);
    assert_eq!(
        runtime.store().read_checkpoint(CHECKPOINT).await.unwrap(),
        ahead + 10
    );
}
