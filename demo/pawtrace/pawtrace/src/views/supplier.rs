//! Suppliers: one row per supplier.

use triad_core::blocks::{Projection, projection};
use triad_core::prelude::*;

use crate::supplier::{Registered, SupplierEvent, TermsUpdated};

/// A supplier as the ERP lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SupplierRow {
    /// Name.
    pub name: String,
    /// Email for purchase orders.
    pub email: String,
    /// Days from order to delivery.
    pub lead_time_days: u32,
}

/// One row per supplier.
pub fn supplier_view() -> Projection<SupplierRow> {
    projection::<SupplierRow>("SupplierView")
        .doc("One row per supplier: name, order email and lead time.")
        .lifecycle(Lifecycle::Background)
        .on::<Registered, _>(|row, e| {
            row.name.clone_from(&e.name);
            row.email.clone_from(&e.email);
            row.lead_time_days = e.lead_time_days;
        })
        .on::<TermsUpdated, _>(|row, e| {
            row.email.clone_from(&e.email);
            row.lead_time_days = e.lead_time_days;
        })
        .behaviors(|scenario| {
            vec![
                scenario("a supplier registered and updated")
                    .given::<crate::supplier::Supplier>(
                        "sup-northwood",
                        SupplierEvent::from(Registered {
                            name: "Northwood".into(),
                            email: "a@n.example".into(),
                            lead_time_days: 5,
                        }),
                    )
                    .given::<crate::supplier::Supplier>(
                        "sup-northwood",
                        SupplierEvent::from(TermsUpdated {
                            email: "po@n.example".into(),
                            lead_time_days: 7,
                        }),
                    )
                    .then_row(
                        "sup-northwood",
                        SupplierRow {
                            name: "Northwood".into(),
                            email: "po@n.example".into(),
                            lead_time_days: 7,
                        },
                    ),
            ]
        })
}

triad_core::bind_projection!(SupplierRow, "SupplierView", 1);
