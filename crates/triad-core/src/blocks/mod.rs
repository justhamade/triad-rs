//! Self-contained blocks for aggregates, commands, events, projections, queries and processes.
//!
//! Each block is one declarative definition: docs, route, types, rule and behaviors. The blocks
//! compile into the same [`crate::Declaration`] the catalog, the gate, OpenAPI and the runtime
//! already consume. The legacy [`crate::Aggregate`] trait stays supported.
//!
//! ```ignore
//! command::<Account>("Withdraw")
//!     .post("/accounts/{id}/withdraw")
//!     .summary("Withdraw money")
//!     .input::<Withdraw>()
//!     .emits::<Withdrawn>()
//!     .rejects(AccountError::NotOpen, 409, "The account has not been opened")
//!     .decide(|account, input| { /* one event, or a declared error */ })
//!     .behaviors(|scenario| vec![
//!         scenario("rejected when closed")
//!             .when(Withdraw { amount_cents: cents(1) })
//!             .then_rejected(AccountError::NotOpen)
//!             .and_status(409),
//!     ])
//! ```

mod aggregate;
mod command;
mod event;
mod phrase;
mod process;
mod projection;
mod query;

pub use aggregate::{
    Aggregate, AggregateBlock, AggregateBuilder, BoundAggregate, NoEvolve, aggregate, cached,
};
pub use command::{
    Behavior, BehaviorDraft, Command, CommandBuilder, CommandVariant, Many, Missing, One, Set,
    command, command_name,
};
pub use event::{Event, EventBlock, event};
pub use phrase::TABLE as PHRASES;
pub use process::{
    CommandInput, CommandIntent, Process, ProcessBehavior, ProcessDraft, ReactCtx, process,
};
pub(crate) use projection::try_install as try_install_projection;
pub use projection::{
    Projection, ProjectionBehavior, ProjectionDraft, Row, install as install_projection,
    installed as installed_projection, installed_shared as installed_projection_shared, projection,
};
pub use query::{Problem, Query, QueryBehavior, QueryDraft, query};

pub(crate) use aggregate::response_for;
pub use phrase::check_http;
pub(crate) use phrase::check_outcome;
pub(crate) use phrase::response_status;
pub use process::ProcessModel;

#[doc(hidden)]
pub mod __dispatch {
    //! Picks [`AggregateBlock::dispatch_typed`] for a [`CommandVariant`] enum and
    //! [`AggregateBlock::dispatch`] for any other, at compile time (autoref specialization).

    use serde::Serialize;

    use super::{Aggregate, AggregateBlock, CommandVariant};
    use crate::Ctx;

    /// The command being dispatched.
    pub struct Probe<'a, C>(pub &'a C);

    /// Chosen when `C` is a `commands!` enum.
    pub trait ByType<A: Aggregate> {
        /// Runs the command.
        #[allow(clippy::missing_errors_doc)]
        fn run(
            &self,
            block: &AggregateBlock<A>,
            state: &A,
            ctx: &Ctx,
        ) -> Result<Vec<A::Event>, A::Error>;
    }

    impl<A: Aggregate, C: CommandVariant + Serialize> ByType<A> for &Probe<'_, C> {
        fn run(
            &self,
            block: &AggregateBlock<A>,
            state: &A,
            ctx: &Ctx,
        ) -> Result<Vec<A::Event>, A::Error> {
            block.dispatch_typed(state, self.0, ctx)
        }
    }

    /// Chosen for any other serializable command enum.
    pub trait ByJson<A: Aggregate> {
        /// Runs the command.
        #[allow(clippy::missing_errors_doc)]
        fn run(
            &self,
            block: &AggregateBlock<A>,
            state: &A,
            ctx: &Ctx,
        ) -> Result<Vec<A::Event>, A::Error>;
    }

    impl<A: Aggregate, C: Serialize> ByJson<A> for Probe<'_, C> {
        fn run(
            &self,
            block: &AggregateBlock<A>,
            state: &A,
            ctx: &Ctx,
        ) -> Result<Vec<A::Event>, A::Error> {
            block.dispatch(state, self.0, ctx)
        }
    }
}

/// Builds the event enum and implements [`Event`](self::Event) for each payload.
///
/// Payloads are the variant names: define `struct Opened` before the macro. The enum is
/// externally tagged, so stored JSON stays `{"Opened": {..}}`.
#[macro_export]
macro_rules! events {
    (
        $(#[$enum_meta:meta])*
        $vis:vis enum $name:ident for $agg:ty {
            $($(#[$var_meta:meta])* $variant:ident),* $(,)?
        }
    ) => {
        $(#[$enum_meta])*
        #[derive(Clone, Debug, PartialEq, ::serde::Serialize, ::serde::Deserialize, ::schemars::JsonSchema, $crate::Variants)]
        $vis enum $name {
            $($(#[$var_meta])* $variant($variant)),*
        }
        $(
            impl ::std::convert::From<$variant> for $name {
                fn from(value: $variant) -> Self {
                    Self::$variant(value)
                }
            }
            impl $crate::blocks::Event for $variant {
                const NAME: &'static str = stringify!($variant);
                const AGGREGATE: &'static str = <$agg as $crate::blocks::Aggregate>::NAME;
            }
        )*
    };
}

/// Builds the command enum as externally tagged newtype variants, one per input struct.
#[macro_export]
macro_rules! commands {
    (
        $(#[$enum_meta:meta])*
        $vis:vis enum $name:ident for $agg:ty {
            $($(#[$var_meta:meta])* $variant:ident),* $(,)?
        }
    ) => {
        $(#[$enum_meta])*
        #[derive(Clone, Debug, PartialEq, ::serde::Serialize, ::serde::Deserialize, ::schemars::JsonSchema, $crate::Variants)]
        $vis enum $name {
            $($(#[$var_meta])* $variant($variant)),*
        }
        impl $crate::blocks::CommandVariant for $name {
            fn variant(&self) -> (&'static str, &dyn ::std::any::Any) {
                match self {
                    $($name::$variant(input) => (stringify!($variant), input)),*
                }
            }
        }
        $(
            impl $crate::blocks::CommandInput<$name> for $variant {
                fn into_command(self) -> $name {
                    $name::$variant(self)
                }
            }
        )*
        const _: () = {
            fn _assert_aggregate() {
                let _ = stringify!($agg);
            }
        };
    };
}

/// Implements the legacy [`Aggregate`](crate::Aggregate) and [`Spec`](crate::Spec) traits by
/// calling `build` once and dispatching each command to its own `decide`.
///
/// The block lives in a `static` of its own for each bound type
/// ([`BoundAggregate`](crate::blocks::BoundAggregate)), so `decide` and `evolve` read it without
/// a lock or a copy.
///
/// `build` is `fn() -> AggregateBlock<State>`. The legacy trait stays so the runtime, HTTP and
/// the web UI keep one code path.
#[macro_export]
macro_rules! bind_aggregate {
    ($state:ty, $command:ty, $build:path) => {
        impl $crate::Aggregate for $state {
            const NAME: &'static str = <$state as $crate::blocks::Aggregate>::NAME;
            type Id = <$state as $crate::blocks::Aggregate>::Id;
            type Command = $command;
            type Event = <$state as $crate::blocks::Aggregate>::Event;
            type Error = <$state as $crate::blocks::Aggregate>::Error;

            fn initial() -> Self {
                <$state as $crate::blocks::Aggregate>::initial()
            }

            fn decide(
                &self,
                command: &Self::Command,
                ctx: &$crate::Ctx,
            ) -> Result<Vec<Self::Event>, Self::Error> {
                // A `commands!` enum takes the typed path; a hand-written one goes through JSON.
                // Method lookup on `&&Probe` prefers the `CommandVariant` impl when it applies.
                #[allow(unused_imports)]
                use $crate::blocks::__dispatch::{ByJson as _, ByType as _};
                let block = <$state as $crate::blocks::BoundAggregate>::bound_block();
                (&&$crate::blocks::__dispatch::Probe(command)).run(block, self, ctx)
            }

            fn evolve(&mut self, event: &Self::Event) {
                <$state as $crate::blocks::BoundAggregate>::bound_block().evolve_state(self, event);
            }

            fn declaration() -> $crate::Declaration {
                <$state as $crate::blocks::BoundAggregate>::bound_block().to_declaration()
            }

            fn invariants() -> Vec<$crate::Invariant<Self>> {
                <$state as $crate::blocks::BoundAggregate>::bound_block().invariants()
            }

            fn state_schema() -> Option<::serde_json::Value> {
                Some($crate::schema_for::<Self>())
            }

            fn registration_notes() -> Vec<String> {
                <$state as $crate::blocks::BoundAggregate>::bound_block().registration_notes()
            }
        }

        impl $crate::Spec for $state {
            fn scenarios() -> Vec<$crate::Scenario<Self>> {
                <$state as $crate::blocks::BoundAggregate>::bound_block().to_scenarios()
            }
        }

        impl $crate::blocks::BoundAggregate for $state {
            fn bound_block() -> &'static $crate::blocks::AggregateBlock<$state> {
                static BLOCK: ::std::sync::OnceLock<$crate::blocks::AggregateBlock<$state>> =
                    ::std::sync::OnceLock::new();
                BLOCK.get_or_init($build)
            }
        }
    };
}

/// Implements [`Projection`](crate::Projection) for a row by folding with the installed block.
///
/// Call [`App::projection_block`](crate::App::projection_block) so the block is installed before
/// the runner asks the trait for `reads` or `apply`. `$version` must match [`.version`](crate::blocks::Projection::version).
#[macro_export]
macro_rules! bind_projection {
    ($row:ty, $name:literal, $version:expr) => {
        impl $crate::Projection for $row {
            const NAME: &'static str = $name;
            const VERSION: u32 = $version;

            fn doc() -> &'static str {
                $crate::blocks::installed_projection_shared::<$row>().doc_text()
            }

            fn storage() -> $crate::ProjectionStorage {
                $crate::blocks::installed_projection_shared::<$row>().storage_value()
            }

            fn reads() -> &'static [&'static str] {
                static READS: ::std::sync::OnceLock<&'static [&'static str]> =
                    ::std::sync::OnceLock::new();
                READS.get_or_init(|| {
                    $crate::blocks::installed_projection_shared::<$row>().leak_reads()
                })
            }

            fn key(record: &$crate::RecordedEvent) -> Option<String> {
                $crate::blocks::installed_projection_shared::<$row>().key(record)
            }

            fn apply(
                row: Option<Self>,
                record: &$crate::RecordedEvent,
            ) -> Result<Option<Self>, String> {
                $crate::blocks::installed_projection_shared::<$row>().apply_typed(row, record)
            }

            fn scenarios() -> Vec<$crate::ProjectionScenario<Self>> {
                $crate::blocks::installed_projection_shared::<$row>().scenario_list()
            }
        }
    };
}
