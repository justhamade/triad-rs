//! Order queries: one order, a shopper's history, the back-office list and payments still pending.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::json;
use triad_core::blocks::query;
use triad_core::prelude::*;
use triad_core::{QueryDecl, QueryScenario};

use crate::access;
use crate::order::{OrderEvent, OrderStatus, placed_from, sample_place};
use crate::views::{OrderRow, order_row_placed};

use super::{
    Page, desc, matches, office, owns_order, page_param, refused, require_office, scope_owner,
    shopper_or_staff, text, with_owner_params,
};

/// One order with its payment and timeline. Live: the confirmation page follows it.
pub fn order_detail() -> QueryDecl {
    with_owner_params(query::<OrderRow>("OrderDetail")
        .get("/q/orders/{order_id}")
        .summary("One order: lines, totals, address, payment and every step. A shopper only sees their own.")
        .by_key("order_id")
        .keep_row(owns_order)
        .live()
        .authorize(shopper_or_staff)
        .scope(scope_owner)
        .behaviors(|scenario| {
            vec![
                scenario("a placed order")
                    .given::<crate::order::Order>(
                        "ord_1",
                        OrderEvent::from(placed_from(&sample_place(), 10)),
                    )
                    .header(access::HDR_CUSTOMER, sample_place().customer_id.clone())
                    .param("order_id", "ord_1")
                    .then_row(order_row_placed(), "response status is 200"),
                scenario("an unknown order")
                    .header(access::HDR_CUSTOMER, sample_place().customer_id.clone())
                    .param("order_id", "ord_9")
                    .then("response status is 404"),
                scenario("another customer's order is not found")
                    .given::<crate::order::Order>(
                        "ord_1",
                        OrderEvent::from(placed_from(&sample_place(), 10)),
                    )
                    .header(access::HDR_CUSTOMER, "cus_other")
                    .param("order_id", "ord_1")
                    .param("customer_id", "cus_other")
                    .then("response status is 404"),
                scenario("a stranger is refused")
                    .param("order_id", "ord_1")
                    .then("response status is 401"),
            ]
        })
        .into())
}

/// One order in a list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct OrderSummary {
    /// Order id.
    pub id: String,
    /// Customer.
    pub customer_id: String,
    /// Customer name.
    pub name: String,
    /// City.
    pub city: String,
    /// Where it is.
    pub status: OrderStatus,
    /// Units across lines.
    pub items: u32,
    /// Total, in cents.
    pub total_cents: u64,
    /// When it was placed.
    pub placed_at: i64,
}

impl OrderSummary {
    fn of(id: &str, r: &OrderRow) -> Self {
        Self {
            id: id.to_owned(),
            customer_id: r.customer_id.clone(),
            name: r.name.clone(),
            city: r.city.clone(),
            status: r.status,
            items: r.lines.iter().map(|l| l.qty).sum(),
            total_cents: r.total_cents,
            placed_at: r.placed_at,
        }
    }
}

fn sample_summary() -> OrderSummary {
    let r = order_row_placed();
    OrderSummary::of("ord_1", &r)
}

/// A customer's orders, newest first.
pub fn order_history() -> QueryDecl {
    QueryDecl::new("OrderHistory")
        .route("/q/order-history")
        .doc("One customer's orders, newest first. The customer id is taken from the session.")
        .param("customer_id")
        .http_phrases()
        .authorize(Arc::new(|headers| {
            shopper_or_staff(headers).map_err(|problem| triad_core::query::AuthFailure {
                status: problem.status,
                detail: problem.detail,
            })
        }))
        .scope(Arc::new(|headers, params| {
            scope_owner(headers, params).map_err(|problem| triad_core::query::AuthFailure {
                status: problem.status,
                detail: problem.detail,
            })
        }))
        .select(|rows: &BTreeMap<String, OrderRow>, params| {
            let customer = text(params, "customer_id").unwrap_or_default();
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(_, r)| r.customer_id == customer && r.status != OrderStatus::New)
                .map(|(id, r)| OrderSummary::of(id, r))
                .collect();
            out.sort_by_key(|o| std::cmp::Reverse(o.placed_at));
            Ok(out)
        })
        .scenario(
            QueryScenario::new("only this customer's orders")
                .given(
                    "Order",
                    "ord_1",
                    OrderEvent::from(placed_from(&sample_place(), 10)),
                )
                .given(
                    "Order",
                    "ord_2",
                    OrderEvent::from(crate::order::Placed {
                        customer_id: "cus_2".into(),
                        ..placed_from(&sample_place(), 20)
                    }),
                )
                .headers(vec![(
                    access::HDR_CUSTOMER.into(),
                    sample_place().customer_id.clone(),
                )])
                .params(json!({"customer_id": sample_place().customer_id}))
                .phrases(vec!["response status is 200".into()])
                .expect(vec![sample_summary()]),
        )
        .scenario(
            QueryScenario::new("another customer's history is refused")
                .headers(vec![(access::HDR_CUSTOMER.into(), "cus_1".into())])
                .params(json!({"customer_id": "cus_2"}))
                .phrases(vec!["response status is 403".into()]),
        )
        .scenario(
            QueryScenario::new("a stranger is refused")
                .params(json!({"customer_id": "cus_1"}))
                .phrases(vec!["response status is 401".into()]),
        )
}

/// Every order for the back office: optional status, search, sort and page.
pub fn orders() -> QueryDecl {
    QueryDecl::new("Orders")
        .authorize(Arc::new(require_office))
        .route("/q/orders")
        .doc("Every placed order, newest first: filter by status or search by order, customer or city; sort by `total` or `placed`; pages of 10.")
        .optional_param("status")
        .optional_param("q")
        .optional_param("sort")
        .optional_param("dir")
        .optional_param("page")
        .live()
        .select(|rows: &BTreeMap<String, OrderRow>, params| {
            let status = text(params, "status");
            let q = text(params, "q");
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(_, r)| r.status != OrderStatus::New)
                .filter(|(_, r)| status.as_deref().is_none_or(|s| format!("{:?}", r.status) == s))
                .filter(|(id, r)| q.as_deref().is_none_or(|q| matches(&[id, &r.name, &r.email, &r.city], q)))
                .map(|(id, r)| OrderSummary::of(id, r))
                .collect();
            let dir = text(params, "dir");
            match text(params, "sort").as_deref() {
                Some("total") => out.sort_by_key(|o| o.total_cents),
                Some("customer") => out.sort_by(|a, b| a.name.cmp(&b.name)),
                _ => out.sort_by_key(|o| o.placed_at),
            }
            if text(params, "sort").is_none() || desc(dir.as_deref()) {
                out.reverse();
            }
            Ok(Page::of(out, page_param(params)))
        })
        .scenario(
            office("paid orders only")
                .given("Order", "ord_1", OrderEvent::from(placed_from(&sample_place(), 10)))
                .given("Order", "ord_2", OrderEvent::from(placed_from(&sample_place(), 20)))
                .given("Order", "ord_2", OrderEvent::from(crate::order::sample_paid(vec![], 1, 21)))
                .params(json!({"status": "Paid"}))
                .expect(Page {
                    items: vec![OrderSummary { id: "ord_2".into(), status: OrderStatus::Paid, placed_at: 20, ..sample_summary() }],
                    page: 1,
                    pages: 1,
                    total: 1,
                }),
        )
        .scenario(refused("a stranger cannot list orders"))
}

/// An order waiting on the card provider.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PendingPayment {
    /// Order id.
    pub id: String,
    /// Customer.
    pub customer_id: String,
    /// Customer name.
    pub name: String,
    /// Amount in cents.
    pub amount_cents: u64,
    /// Card's last four digits.
    pub card_last4: String,
    /// When the shop asked, in ms.
    pub requested_at: i64,
}

/// Orders whose card has been requested and not yet approved, declined or timed out.
pub fn pending_payments() -> QueryDecl {
    QueryDecl::new("PendingPayments")
        .route("/q/pending-payments")
        .doc("Orders waiting for the card provider, oldest first. Admin, ops and support.")
        .live()
        .http_phrases()
        .authorize(Arc::new(|headers| {
            access::require_role(
                headers,
                &[
                    access::Role::Admin,
                    access::Role::Ops,
                    access::Role::Support,
                ],
            )
            .map(|_| ())
            .map_err(|problem| triad_core::query::AuthFailure {
                status: problem.status,
                detail: problem.detail,
            })
        }))
        .select(|rows: &BTreeMap<String, OrderRow>, _params| {
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(_, row)| row.payment == crate::payment::PaymentStatus::Requested)
                .filter_map(|(id, row)| {
                    let requested_at = row
                        .steps
                        .iter()
                        .find(|step| step.event == "Payment.Requested")
                        .map(|step| step.at_ms)?;
                    Some(PendingPayment {
                        id: id.clone(),
                        customer_id: row.customer_id.clone(),
                        name: row.name.clone(),
                        amount_cents: row.total_cents,
                        card_last4: row.card_last4.clone(),
                        requested_at,
                    })
                })
                .collect();
            out.sort_by_key(|row| row.requested_at);
            Ok(out)
        })
        .scenario(
            QueryScenario::new("a requested payment is pending")
                .headers(vec![
                    (access::HDR_ROLE.into(), "support".into()),
                    (access::HDR_STAFF.into(), "staff_jules".into()),
                ])
                .given(
                    "Order",
                    "ord_1",
                    OrderEvent::from(placed_from(&sample_place(), 10)),
                )
                .given(
                    "Payment",
                    "ord_1",
                    crate::payment::PaymentEvent::from(crate::payment::Requested {
                        amount_cents: 6_499,
                        card_last4: "4242".into(),
                        at_ms: 11,
                    }),
                )
                .phrases(vec!["response status is 200".into()])
                .expect(vec![PendingPayment {
                    id: "ord_1".into(),
                    customer_id: sample_place().customer_id,
                    name: sample_place().name,
                    amount_cents: sample_place().subtotal_cents + sample_place().shipping_cents,
                    card_last4: sample_place().card_last4,
                    requested_at: 11,
                }]),
        )
        .scenario(
            QueryScenario::new("a shopper cannot list pending payments")
                .headers(vec![(access::HDR_CUSTOMER.into(), "cus_1".into())])
                .phrases(vec!["response status is 401".into()]),
        )
}
