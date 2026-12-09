//! Purchasing queries: suppliers and purchase orders.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::json;
use triad_core::blocks::query;
use triad_core::{QueryDecl, QueryScenario};

use crate::access;
use crate::purchase_order::{Drafted, PoStatus, PurchaseOrderEvent, Submitted};
use crate::supplier::{Registered, SupplierEvent};
use crate::views::{PurchaseOrderRow, SupplierRow};

use super::{Keyed, office, refused, require_office, text};

/// Every supplier, by name.
pub fn suppliers() -> QueryDecl {
    QueryDecl::new("Suppliers")
        .authorize(Arc::new(require_office))
        .route("/q/suppliers")
        .doc("Every supplier, by name.")
        .select(|rows: &BTreeMap<String, SupplierRow>, _| {
            let mut out: Vec<_> = rows
                .iter()
                .map(|(id, r)| Keyed::new(id.clone(), r.clone()))
                .collect();
            out.sort_by(|a, b| a.row.name.cmp(&b.row.name));
            Ok(out)
        })
        .scenario(
            office("by name")
                .given(
                    "Supplier",
                    "sup-b",
                    SupplierEvent::from(Registered {
                        name: "Northwood".into(),
                        email: "po@n.example".into(),
                        lead_time_days: 5,
                    }),
                )
                .given(
                    "Supplier",
                    "sup-a",
                    SupplierEvent::from(Registered {
                        name: "Aqua Depot".into(),
                        email: "po@a.example".into(),
                        lead_time_days: 9,
                    }),
                )
                .params(json!({}))
                .expect(vec![
                    Keyed::new(
                        "sup-a",
                        SupplierRow {
                            name: "Aqua Depot".into(),
                            email: "po@a.example".into(),
                            lead_time_days: 9,
                        },
                    ),
                    Keyed::new(
                        "sup-b",
                        SupplierRow {
                            name: "Northwood".into(),
                            email: "po@n.example".into(),
                            lead_time_days: 5,
                        },
                    ),
                ]),
        )
        .scenario(refused("a stranger cannot list suppliers"))
}

/// Purchase orders, newest first; optional status and supplier.
pub fn purchase_orders() -> QueryDecl {
    QueryDecl::new("PurchaseOrders")
        .route("/q/purchase-orders")
        .doc("Purchase orders, newest first; filter by status (`Draft`, `Submitted`, `Received`, `Cancelled`) or supplier.")
        .optional_param("status")
        .optional_param("supplier_id")
        .live()
        .authorize(Arc::new(|headers| {
            access::require_role(headers, &[access::Role::Admin, access::Role::Ops]).map(|_| ()).map_err(|problem| {
                triad_core::query::AuthFailure { status: problem.status, detail: problem.detail }
            })
        }))
        .select(|rows: &BTreeMap<String, PurchaseOrderRow>, params| {
            let status = text(params, "status");
            let supplier = text(params, "supplier_id");
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(_, r)| r.status != PoStatus::New)
                .filter(|(_, r)| status.as_deref().is_none_or(|s| format!("{:?}", r.status) == s))
                .filter(|(_, r)| supplier.as_deref().is_none_or(|s| r.supplier_id == s))
                .map(|(id, r)| Keyed::new(id.clone(), r.clone()))
                .collect();
            out.sort_by(|a, b| b.row.drafted_at.cmp(&a.row.drafted_at).then(b.id.cmp(&a.id)));
            Ok(out)
        })
        .scenario({
            let drafted = |at_ms| PurchaseOrderEvent::from(Drafted { supplier_id: "sup-northwood".into(), sku: "DOG-1".into(), qty: 24, unit_cost_cents: 3_900, at_ms });
            let base = PurchaseOrderRow { supplier_id: "sup-northwood".into(), sku: "DOG-1".into(), qty: 24, unit_cost_cents: 3_900, status: PoStatus::Draft, drafted_at: 1, submitted_at: None, received_at: None, cancel_reason: None };
            QueryScenario::new("drafts only")
                .headers(vec![
                    (access::HDR_ROLE.into(), "ops".into()),
                    (access::HDR_STAFF.into(), "staff_riley".into()),
                ])
                .given("PurchaseOrder", "PO-1", drafted(1))
                .given("PurchaseOrder", "PO-2", drafted(2))
                .given("PurchaseOrder", "PO-2", PurchaseOrderEvent::from(Submitted { at_ms: 3 }))
                .params(json!({"status": "Draft"}))
                .phrases(vec!["response status is 200".into()])
                .expect(vec![Keyed::new("PO-1", base)])
        })
        .scenario(
            QueryScenario::new("support cannot list purchase orders")
                .headers(vec![
                    (access::HDR_ROLE.into(), "support".into()),
                    (access::HDR_STAFF.into(), "staff_jules".into()),
                ])
                .phrases(vec!["response status is 403".into()]),
        )
        .scenario(
            QueryScenario::new("a stranger cannot list purchase orders")
                .phrases(vec!["response status is 401".into()]),
        )
}

/// One purchase order.
pub fn purchase_order_detail() -> QueryDecl {
    query::<PurchaseOrderRow>("PurchaseOrderDetail")
        .get("/q/purchase-orders/{po_id}")
        .summary(
            "One purchase order: supplier, product, units, cost and status. Admin and ops only.",
        )
        .by_key("po_id")
        .authorize(|headers| {
            access::require_role(headers, &[access::Role::Admin, access::Role::Ops]).map(|_| ())
        })
        .behaviors(|scenario| {
            vec![
                scenario("a drafted purchase order")
                    .given::<crate::purchase_order::PurchaseOrder>(
                        "PO-1",
                        PurchaseOrderEvent::from(Drafted {
                            supplier_id: "sup-northwood".into(),
                            sku: "DOG-1".into(),
                            qty: 24,
                            unit_cost_cents: 3_900,
                            at_ms: 1,
                        }),
                    )
                    .header(access::HDR_ROLE, "admin")
                    .header(access::HDR_STAFF, "staff_sam")
                    .param("po_id", "PO-1")
                    .then_row(
                        PurchaseOrderRow {
                            supplier_id: "sup-northwood".into(),
                            sku: "DOG-1".into(),
                            qty: 24,
                            unit_cost_cents: 3_900,
                            status: PoStatus::Draft,
                            drafted_at: 1,
                            submitted_at: None,
                            received_at: None,
                            cancel_reason: None,
                        },
                        "response status is 200",
                    ),
                scenario("an unknown purchase order")
                    .header(access::HDR_ROLE, "ops")
                    .header(access::HDR_STAFF, "staff_riley")
                    .param("po_id", "PO-9")
                    .then("response status is 404"),
                scenario("support cannot read a purchase order")
                    .header(access::HDR_ROLE, "support")
                    .header(access::HDR_STAFF, "staff_jules")
                    .param("po_id", "PO-1")
                    .then("response status is 403"),
                scenario("a stranger cannot read a purchase order")
                    .param("po_id", "PO-1")
                    .then("response status is 401"),
            ]
        })
        .into()
}
