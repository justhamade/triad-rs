//! `bind_aggregate!` builds an aggregate's block once, and `decide` and `evolve` borrow that one
//! block.
//!
//! Before, every `decide` and `evolve` took a process-wide lock and copied the whole block, so
//! loading a stream of N events copied it N times (`examples/load_bench.rs` in triad-runtime
//! measures the difference). This file is its own test binary so the build count is not shared
//! with other tests.

use std::sync::atomic::{AtomicUsize, Ordering};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use triad_core::blocks::{Aggregate as BlockAggregate, BoundAggregate, aggregate, command};
use triad_core::prelude::*;

static BUILDS: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
struct Tally {
    count: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
struct Bump {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
struct Bumped {}

triad_core::events! {
    enum TallyEvent for Tally {
        Bumped,
    }
}

triad_core::commands! {
    enum TallyCommand for Tally {
        Bump,
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
enum TallyError {}

impl std::fmt::Display for TallyError {
    fn fmt(&self, _formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match *self {}
    }
}

impl std::error::Error for TallyError {}

impl DomainError for TallyError {
    fn code(&self) -> &'static str {
        match *self {}
    }
}

impl BlockAggregate for Tally {
    const NAME: &'static str = "Tally";
    type Id = String;
    type Event = TallyEvent;
    type Error = TallyError;

    fn initial() -> Self {
        Self::default()
    }
}

fn tally() -> triad_core::blocks::AggregateBlock<Tally> {
    BUILDS.fetch_add(1, Ordering::SeqCst);
    aggregate::<Tally>()
        .doc("Counts bumps.")
        .evolve(|tally, event| match event {
            TallyEvent::Bumped(_) => tally.count += 1,
        })
        .command(
            command::<Tally>("Bump")
                .summary("Bump the count")
                .input::<Bump>()
                .emits::<Bumped>()
                .decide(|_tally, _input| Ok(Bumped {})),
        )
}

triad_core::bind_aggregate!(Tally, TallyCommand, tally);

#[test]
fn the_block_is_built_once_however_many_commands_and_events_run() {
    let ctx = Ctx::new(1);
    let mut state = <Tally as Aggregate>::initial();
    for _ in 0..1_000 {
        let events = state
            .decide(&TallyCommand::Bump(Bump {}), &ctx)
            .expect("bump is accepted");
        for event in &events {
            state.evolve(event);
        }
    }
    let _ = <Tally as Aggregate>::declaration();
    let _ = <Tally as Spec>::scenarios();
    assert_eq!(state.count, 1_000);
    assert_eq!(BUILDS.load(Ordering::SeqCst), 1);
    assert!(std::ptr::eq(Tally::bound_block(), Tally::bound_block()));
}
