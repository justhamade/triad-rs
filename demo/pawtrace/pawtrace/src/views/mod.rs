//! Read models: one row per stream, folded from events. A row's key is the stream id, so
//! aggregates that share an id fold into one row: `Order` and `Payment` (the order id) make one
//! order row, and every product event makes one catalog row.
//!
//! One module per domain. Everything is re-exported here, so `crate::views::CatalogRow` and
//! the other paths stay as they were.

mod catalog;
mod customer;
mod follow_up;
mod funnel;
mod order;
mod purchase_order;
mod supplier;

pub use catalog::*;
pub use customer::*;
pub use follow_up::*;
pub use funnel::*;
pub use order::*;
pub use purchase_order::*;
pub use supplier::*;
