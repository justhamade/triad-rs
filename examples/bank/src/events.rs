//! Account events. Each payload struct is written once; `events!` builds the enum, the `From`
//! conversions and the `Event` impls. The enum is externally tagged, so stored JSON is still
//! `{"Opened": {..}}`. Each payload struct is what a command `.emits` and a projection `.on` names.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The account was opened.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Opened {
    /// Owner reference.
    pub owner: String,
    /// Allowed overdraft in cents.
    pub overdraft_limit_cents: u64,
}

/// Funds were deposited.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Deposited {
    /// Amount in cents.
    pub amount_cents: std::num::NonZeroU64,
}

/// Funds were withdrawn.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Withdrawn {
    /// Amount in cents.
    pub amount_cents: std::num::NonZeroU64,
}

triad_core::events! {
    /// Events emitted by [`crate::Account`].
    pub enum AccountEvent for crate::Account {
        /// The account was opened.
        Opened,
        /// Funds were deposited.
        Deposited,
        /// Funds were withdrawn.
        Withdrawn,
    }
}
