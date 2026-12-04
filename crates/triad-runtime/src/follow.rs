//! Projections, policy dispatch, and durable timers.
//!
//! All three advance by the caller's clock or by the global log position. Delivery is
//! at-least-once: a crash after the effect and before the checkpoint or completion replays the
//! same record or timer. Apply and `decide` must be idempotent (event id, payment id, or the
//! timer id used as an idempotency key).

use std::future::Future;

use triad_core::Aggregate;

use crate::policy::{Intent, Policy, PolicyContext};
use crate::store::{LogRecord, NewTimer, Store, StoreError};

/// How far a projection or policy has caught up.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FollowReport {
    /// Last consumed log position, or `0` when nothing has been consumed.
    pub position: u64,
    /// Highest log position in the store.
    pub head: u64,
    /// `head - position`.
    pub lag: u64,
    /// Records applied in this call.
    pub applied: u32,
}

/// Folds one page of the log into `apply` and checkpoints `name`.
///
/// `apply` may see the same record again after a crash. Starting again from position 0 is
/// [`reset_projection`] then [`project`].
///
/// # Errors
/// Store failures.
pub async fn project<S, F>(
    store: &S,
    name: &str,
    batch: u32,
    mut apply: F,
) -> Result<FollowReport, StoreError>
where
    S: Store,
    F: FnMut(&LogRecord),
{
    let start = store.read_checkpoint(name).await?;
    let records = store.read_all(start, batch).await?;
    let mut position = start;
    let mut applied = 0u32;
    for record in &records {
        apply(record);
        position = record.position;
        applied += 1;
    }
    if applied > 0 {
        store.write_checkpoint(name, position).await?;
    }
    let head = store.log_head().await?;
    Ok(FollowReport {
        position,
        head,
        lag: head.saturating_sub(position),
        applied,
    })
}

/// Sets a projection or policy back to the start of the log.
///
/// # Errors
/// Store failures.
pub async fn reset_projection<S: Store>(store: &S, name: &str) -> Result<(), StoreError> {
    store.write_checkpoint(name, 0).await
}

/// Why [`drive_policy`] stopped.
#[derive(Debug, thiserror::Error)]
pub enum DriveError {
    /// The store failed.
    #[error("{0}")]
    Store(#[from] StoreError),
    /// A log payload was not the policy's event.
    #[error("could not decode {aggregate} event {event_type}: {message}")]
    Decode {
        /// Aggregate name.
        aggregate: String,
        /// Event variant.
        event_type: String,
        /// Serde error.
        message: String,
    },
    /// The caller's dispatch failed.
    #[error("{0}")]
    Dispatch(String),
}

/// Reads new events for `P::Source`, turns them into [`Intent`]s, and dispatches those intents.
///
/// The checkpoint is written only after `dispatch` returns `Ok` for every intent of a record, so
/// a failed dispatch is retried. `dispatch` should execute the command with the record's event
/// id as the idempotency key when a duplicate would be harmful.
///
/// # Errors
/// Store, decode, or dispatch failures.
pub async fn drive_policy<S, P, F, Fut>(
    store: &S,
    name: &str,
    batch: u32,
    mut dispatch: F,
) -> Result<FollowReport, DriveError>
where
    S: Store,
    P: Policy,
    F: FnMut(Intent, &LogRecord) -> Fut,
    Fut: Future<Output = Result<(), String>>,
{
    let start = store.read_checkpoint(name).await?;
    let records = store.read_all(start, batch).await?;
    let mut position = start;
    let mut applied = 0u32;
    for record in &records {
        if record.aggregate == P::Source::NAME {
            let event: <P::Source as Aggregate>::Event =
                serde_json::from_value(record.payload.clone()).map_err(|err| {
                    DriveError::Decode {
                        aggregate: record.aggregate.clone(),
                        event_type: record.event_type.clone(),
                        message: err.to_string(),
                    }
                })?;
            let ctx = PolicyContext {
                meta: &record.meta,
                stream_id: &record.stream_id,
                event_id: &record.event_id,
                position: record.position,
            };
            for intent in P::react(&event, &ctx) {
                dispatch(intent, record)
                    .await
                    .map_err(DriveError::Dispatch)?;
            }
        }
        position = record.position;
        applied += 1;
        store.write_checkpoint(name, position).await?;
    }
    let head = store.log_head().await?;
    Ok(FollowReport {
        position,
        head,
        lag: head.saturating_sub(position),
        applied,
    })
}

/// Stores a timer. The same id is ignored.
///
/// # Errors
/// Store failures.
pub async fn schedule<S: Store>(store: &S, timer: &NewTimer) -> Result<(), StoreError> {
    store.schedule_timer(timer).await
}

/// Claims due timers, runs `fire`, and marks each one complete when `fire` succeeds.
///
/// `now_ms` is the caller's clock. A timer whose claim lease (`lease_ms`) has expired and that
/// was not completed is claimed again.
///
/// # Errors
/// Store failures, or the first `fire` error. That timer stays uncompleted.
pub async fn fire_due<S, F, Fut>(
    store: &S,
    now_ms: i64,
    lease_ms: i64,
    limit: u32,
    mut fire: F,
) -> Result<u32, DriveError>
where
    S: Store,
    F: FnMut(crate::store::DueTimer) -> Fut,
    Fut: Future<Output = Result<(), String>>,
{
    let due = store.claim_due_timers(now_ms, lease_ms, limit).await?;
    let mut fired = 0u32;
    for timer in due {
        fire(timer.clone()).await.map_err(DriveError::Dispatch)?;
        store.complete_timer(&timer.id).await?;
        fired += 1;
    }
    Ok(fired)
}
