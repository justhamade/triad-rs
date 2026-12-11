//! A `commands!` enum reaches its block without JSON; a hand-written enum still goes through it.

use std::sync::atomic::{AtomicUsize, Ordering};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize, Serializer};
use triad_core::blocks::{Aggregate as BlockAggregate, AggregateBlock, aggregate, command};
use triad_core::prelude::*;

/// Times any `Tap` input was serialized.
static SERIALIZED: AtomicUsize = AtomicUsize::new(0);

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
struct Meter {
    taps: u32,
}

/// An input that counts its own serializations.
#[derive(Clone, Debug, PartialEq, Deserialize, JsonSchema)]
struct Tap {
    times: u32,
}

impl Serialize for Tap {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        SERIALIZED.fetch_add(1, Ordering::SeqCst);
        #[derive(Serialize)]
        struct Body {
            times: u32,
        }
        Body { times: self.times }.serialize(serializer)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
struct Tapped {
    times: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
struct Reset {}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
struct WasReset {}

triad_core::events! {
    enum MeterEvent for Meter {
        Tapped,
        WasReset,
    }
}

triad_core::commands! {
    enum MeterCommand for Meter {
        Tap,
        Reset,
    }
}

/// The same commands, written by hand: no `CommandVariant`, so dispatch goes through JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
enum HandCommand {
    Tap { times: u32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
enum MeterError {
    TooMany,
}

impl std::fmt::Display for MeterError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("too many taps")
    }
}

impl std::error::Error for MeterError {}

impl DomainError for MeterError {
    fn code(&self) -> &'static str {
        "meter.too_many"
    }
}

impl BlockAggregate for Meter {
    const NAME: &'static str = "Meter";
    type Id = String;
    type Event = MeterEvent;
    type Error = MeterError;

    fn initial() -> Self {
        Self::default()
    }
}

fn meter() -> AggregateBlock<Meter> {
    aggregate::<Meter>()
        .evolve(|meter, event| match event {
            MeterEvent::Tapped(Tapped { times }) => {
                meter.taps = meter.taps.saturating_add(*times);
            }
            MeterEvent::WasReset(_) => meter.taps = 0,
        })
        .command(
            command::<Meter>("Tap")
                .input::<Tap>()
                .emits::<Tapped>()
                .rejects(MeterError::TooMany, 422, "Tap fewer times.")
                .decide(|_meter, input| {
                    if input.times > 10 {
                        return Err(MeterError::TooMany);
                    }
                    Ok(Tapped { times: input.times })
                }),
        )
        .command(
            command::<Meter>("Reset")
                .input::<Reset>()
                .emits::<WasReset>()
                .decide(|_meter, _input| Ok(WasReset {})),
        )
}

triad_core::bind_aggregate!(Meter, MeterCommand, meter);

#[test]
fn a_commands_enum_reaches_its_rule_without_serializing_the_input() {
    let before = SERIALIZED.load(Ordering::SeqCst);
    let events = Aggregate::decide(
        &<Meter as Aggregate>::initial(),
        &MeterCommand::Tap(Tap { times: 3 }),
        &Ctx::new(0),
    )
    .unwrap();
    assert_eq!(events, vec![MeterEvent::Tapped(Tapped { times: 3 })]);
    let error = Aggregate::decide(
        &<Meter as Aggregate>::initial(),
        &MeterCommand::Tap(Tap { times: 11 }),
        &Ctx::new(0),
    )
    .unwrap_err();
    assert_eq!(error, MeterError::TooMany);
    assert_eq!(SERIALIZED.load(Ordering::SeqCst), before);
}

#[test]
fn typed_and_json_dispatch_agree() {
    let block = meter();
    let state = <Meter as Aggregate>::initial();
    let ctx = Ctx::new(0);
    let typed = block.dispatch_typed(&state, &MeterCommand::Tap(Tap { times: 2 }), &ctx);
    let by_json = block.dispatch(&state, &HandCommand::Tap { times: 2 }, &ctx);
    assert_eq!(typed, by_json);
    assert_eq!(
        block.dispatch_typed(&state, &MeterCommand::Reset(Reset {}), &ctx),
        Ok(vec![MeterEvent::WasReset(WasReset {})])
    );
}
