//! Purchase orders: one row per purchase order.

use triad_core::blocks::{Projection, projection};
use triad_core::prelude::*;

use crate::purchase_order::{
    Drafted, PoCancelled, PoStatus, PurchaseOrderEvent, Received, Submitted,
};

/// A purchase order as the ERP lists it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PurchaseOrderRow {
    /// Supplier.
    pub supplier_id: String,
    /// Product.
    pub sku: String,
    /// Units.
    pub qty: u32,
    /// Cost per unit, in cents.
    pub unit_cost_cents: u64,
    /// Where it is.
    pub status: PoStatus,
    /// When it was drafted.
    pub drafted_at: i64,
    /// When it was submitted.
    pub submitted_at: Option<i64>,
    /// When it arrived.
    pub received_at: Option<i64>,
    /// Why it was cancelled.
    pub cancel_reason: Option<String>,
}

impl PurchaseOrderRow {
    /// `qty * unit_cost_cents`.
    #[must_use]
    pub fn total_cents(&self) -> u64 {
        self.unit_cost_cents * u64::from(self.qty)
    }
}

/// One row per purchase order.
pub fn purchase_order_view() -> Projection<PurchaseOrderRow> {
    projection::<PurchaseOrderRow>("PurchaseOrderView")
        .doc("One row per purchase order: supplier, product, units, cost and status.")
        .lifecycle(Lifecycle::Background)
        .on::<Drafted, _>(|row, e| {
            row.supplier_id.clone_from(&e.supplier_id);
            row.sku.clone_from(&e.sku);
            row.qty = e.qty;
            row.unit_cost_cents = e.unit_cost_cents;
            row.status = PoStatus::Draft;
            row.drafted_at = e.at_ms;
        })
        .on::<Submitted, _>(|row, e| {
            row.status = PoStatus::Submitted;
            row.submitted_at = Some(e.at_ms);
        })
        .on::<Received, _>(|row, e| {
            row.status = PoStatus::Received;
            row.received_at = Some(e.at_ms);
        })
        .on::<PoCancelled, _>(|row, e| {
            row.status = PoStatus::Cancelled;
            row.cancel_reason = Some(e.reason.clone());
        })
        .behaviors(|scenario| {
            let drafted = PurchaseOrderEvent::from(Drafted {
                supplier_id: "sup-northwood".into(),
                sku: "DOG-1".into(),
                qty: 24,
                unit_cost_cents: 3_900,
                at_ms: 1,
            });
            let base = PurchaseOrderRow {
                supplier_id: "sup-northwood".into(),
                sku: "DOG-1".into(),
                qty: 24,
                unit_cost_cents: 3_900,
                status: PoStatus::Received,
                drafted_at: 1,
                submitted_at: Some(2),
                received_at: Some(3),
                cancel_reason: None,
            };
            vec![
                scenario("a purchase order drafted, submitted and received")
                    .given::<crate::purchase_order::PurchaseOrder>("PO-1", drafted.clone())
                    .given::<crate::purchase_order::PurchaseOrder>(
                        "PO-1",
                        PurchaseOrderEvent::from(Submitted { at_ms: 2 }),
                    )
                    .given::<crate::purchase_order::PurchaseOrder>(
                        "PO-1",
                        PurchaseOrderEvent::from(Received {
                            sku: "DOG-1".into(),
                            qty: 24,
                            at_ms: 3,
                        }),
                    )
                    .then_row("PO-1", base.clone()),
                scenario("a purchase order cancelled")
                    .given::<crate::purchase_order::PurchaseOrder>("PO-2", drafted)
                    .given::<crate::purchase_order::PurchaseOrder>(
                        "PO-2",
                        PurchaseOrderEvent::from(PoCancelled {
                            reason: "Too slow".into(),
                        }),
                    )
                    .then_row(
                        "PO-2",
                        PurchaseOrderRow {
                            status: PoStatus::Cancelled,
                            submitted_at: None,
                            received_at: None,
                            cancel_reason: Some("Too slow".into()),
                            ..base
                        },
                    ),
            ]
        })
}

triad_core::bind_projection!(PurchaseOrderRow, "PurchaseOrderView", 1);
