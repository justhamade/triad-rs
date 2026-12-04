//! `triad-runtime`: runs commands against stored aggregates.
//!
//! The domain stays pure (`triad-core`); this crate adds the boring, async part:
//! load → `decide` → check the result against the declaration → append/save atomically.
//!
//! * [`Store`] — the persistence port (event streams, state rows and an outbox).
//! * [`MemoryStore`] — an in-process implementation for tests and local runs.
//! * [`Runtime`] — executes commands for any aggregate registered in an [`App`](triad_core::App).
//!
//! Persistence (event-sourced vs state-stored) and the allowed events/errors come from the
//! registry's catalog, so a command can never write something the model does not declare
//! (fail closed with [`ExecError::UndeclaredBehaviour`]).

mod cache;
mod follow;
mod memory;
mod policy;
mod runtime;
mod store;

pub use follow::{
    DriveError, FollowReport, drive_policy, fire_due, project, reset_projection, schedule,
};
pub use memory::MemoryStore;
pub use policy::{Intent, Policy, PolicyContext, fold_log};
pub use runtime::{ExecError, ExecuteOptions, Executed, Loaded, RetryPolicy, Runtime};
pub use store::{
    ApplyOutcome, CachedCommand, DueTimer, EnrichedEvent, EventMeta, EventWrite, IdempotencyWrite,
    LogRecord, NewEvent, NewTimer, OutboxMessage, Store, StoreError, StoredEvent, new_event_id,
};
