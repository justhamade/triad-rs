//! Funnel: carts that added, checked out and paid.

use triad_core::blocks::{Projection, projection};
use triad_core::prelude::*;

use crate::cart::{CartEvent, CheckedOut, ItemAdded};
use crate::order::{OrderEvent, Paid, Placed, Shipped, placed_from, sample_place};

/// How far one cart or one order got. Carts and orders have different ids, so a cart row
/// counts the first two steps and an order row the last three.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FunnelRow {
    /// The cart had something added (1 or 0).
    pub carts: u32,
    /// Times the cart checked out.
    pub checkouts: u32,
    /// The order was placed (1 or 0).
    pub placed: u32,
    /// The order was paid (1 or 0).
    pub paid: u32,
    /// The order shipped (1 or 0).
    pub shipped: u32,
}

/// One row per cart and per order, for the checkout funnel.
pub fn funnel_view() -> Projection<FunnelRow> {
    projection::<FunnelRow>("FunnelView")
        .doc("Checkout funnel counters: carts with items, checkouts, orders placed, paid and shipped.")
        .lifecycle(Lifecycle::Background)
        .on::<ItemAdded, _>(|row, _| row.carts = 1)
        .on::<CheckedOut, _>(|row, _| row.checkouts += 1)
        .on::<Placed, _>(|row, _| row.placed = 1)
        .on::<Paid, _>(|row, _| row.paid = 1)
        .on::<Shipped, _>(|row, _| row.shipped = 1)
        .behaviors(|scenario| {
            let checked_out = match crate::cart::sample_checked_out() {
                CartEvent::CheckedOut(e) => e,
                _ => unreachable!("sample_checked_out is a CheckedOut event"),
            };
            vec![
                scenario("a cart that checked out, and its order paid and shipped")
                    .given::<crate::cart::Cart>("cart_1", CartEvent::from(ItemAdded { sku: "DOG-1".into(), qty: 1 }))
                    .given::<crate::cart::Cart>("cart_1", CartEvent::from(ItemAdded { sku: "CAT-1".into(), qty: 1 }))
                    .given::<crate::cart::Cart>("cart_1", CartEvent::from(checked_out))
                    .given::<crate::order::Order>("ord_1", OrderEvent::from(placed_from(&sample_place(), 1)))
                    .given::<crate::order::Order>("ord_1", OrderEvent::from(crate::order::sample_paid(vec![], 1, 2)))
                    .given::<crate::order::Order>("ord_1", OrderEvent::from(Shipped { carrier: "Canada Post".into(), at_ms: 3 }))
                    .then_row("cart_1", FunnelRow { carts: 1, checkouts: 1, ..FunnelRow::default() })
                    .and_row("ord_1", FunnelRow { placed: 1, paid: 1, shipped: 1, ..FunnelRow::default() }),
            ]
        })
}

triad_core::bind_projection!(FunnelRow, "FunnelView", 1);
