//! How long one block `decide` takes: through JSON (a hand-written command enum), typed (a
//! `commands!` enum), and a hand-written `match` with the same rule. No store, no runtime.
//!
//! ```sh
//! cargo run --release -p triad-rs-core --example dispatch_bench
//! ```

use std::hint::black_box;
use std::num::NonZeroU64;
use std::time::Instant;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use triad_core::blocks::{Aggregate as BlockAggregate, AggregateBlock, aggregate, command};
use triad_core::prelude::*;

const MAX_CENTS: u64 = 1_000_000;
const CALLS: u32 = 1_000_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
struct Wallet {
    open: bool,
    cents: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
struct Deposit {
    amount_cents: NonZeroU64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
struct Deposited {
    amount_cents: NonZeroU64,
}

triad_core::events! {
    enum WalletEvent for Wallet {
        Deposited,
    }
}

triad_core::commands! {
    enum WalletCommand for Wallet {
        Deposit,
    }
}

/// The same command as a hand-written struct variant: dispatch goes through JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
enum HandCommand {
    Deposit { amount_cents: NonZeroU64 },
}

#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
enum WalletError {
    Closed,
    TooLarge,
}

impl std::fmt::Display for WalletError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.code())
    }
}

impl std::error::Error for WalletError {}

impl DomainError for WalletError {
    fn code(&self) -> &'static str {
        match self {
            Self::Closed => "wallet.closed",
            Self::TooLarge => "wallet.too_large",
        }
    }
}

impl BlockAggregate for Wallet {
    const NAME: &'static str = "Wallet";
    type Id = String;
    type Event = WalletEvent;
    type Error = WalletError;

    fn initial() -> Self {
        Self::default()
    }
}

fn rule(wallet: &Wallet, amount_cents: NonZeroU64) -> Result<Deposited, WalletError> {
    if !wallet.open {
        return Err(WalletError::Closed);
    }
    if amount_cents.get() > MAX_CENTS {
        return Err(WalletError::TooLarge);
    }
    Ok(Deposited { amount_cents })
}

fn wallet() -> AggregateBlock<Wallet> {
    aggregate::<Wallet>()
        .evolve(|wallet, event| match event {
            WalletEvent::Deposited(Deposited { amount_cents }) => {
                wallet.cents = wallet.cents.saturating_add_unsigned(amount_cents.get());
            }
        })
        .command(
            command::<Wallet>("Deposit")
                .input::<Deposit>()
                .emits::<Deposited>()
                .rejects(WalletError::Closed, 409, "Open it first.")
                .rejects(WalletError::TooLarge, 422, "Deposit less.")
                .decide(|wallet, input| rule(wallet, input.amount_cents)),
        )
}

fn nanos_per_call(mut run: impl FnMut()) -> f64 {
    for _ in 0..10_000 {
        run();
    }
    let started = Instant::now();
    for _ in 0..CALLS {
        run();
    }
    started.elapsed().as_secs_f64() * 1e9 / f64::from(CALLS)
}

fn main() {
    let block = wallet();
    let state = Wallet {
        open: true,
        cents: 0,
    };
    let ctx = Ctx::new(0);
    let amount_cents = NonZeroU64::new(5).expect("5");
    let typed = WalletCommand::Deposit(Deposit { amount_cents });
    let by_hand = HandCommand::Deposit { amount_cents };

    let json = nanos_per_call(|| {
        black_box(block.dispatch(&state, black_box(&by_hand), &ctx)).expect("deposit");
    });
    let typed = nanos_per_call(|| {
        black_box(block.dispatch_typed(&state, black_box(&typed), &ctx)).expect("deposit");
    });
    let direct = nanos_per_call(|| {
        let event: WalletEvent = rule(&state, black_box(amount_cents))
            .expect("deposit")
            .into();
        black_box(vec![event]);
    });
    println!("block decide through JSON  {json:>7.1} ns");
    println!("block decide, typed        {typed:>7.1} ns");
    println!("hand-written match         {direct:>7.1} ns");
}
