//! Customer queries: one customer, the CRM list and follow-ups.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::json;
use triad_core::QueryDecl;
use triad_core::blocks::query;
use triad_core::prelude::*;

use crate::access;
use crate::customer::{CustomerEvent, NoteAdded, PurchaseRecorded};
use crate::follow_up::{Completed, FollowUpEvent, Scheduled};
use crate::views::{CustomerRow, FollowUpRow};

use super::{
    Keyed, Page, desc, matches, office, page_param, refused, require_office, scope_owner,
    shopper_or_staff, text, with_owner_params,
};

fn maya_purchase(order_id: &str, total_cents: u64, at_ms: i64) -> CustomerEvent {
    PurchaseRecorded {
        order_id: order_id.into(),
        name: "Maya Chen".into(),
        email: "maya@example.com".into(),
        city: "Vancouver".into(),
        total_cents,
        at_ms,
    }
    .into()
}

fn maya_row() -> CustomerRow {
    CustomerRow {
        name: "Maya Chen".into(),
        email: "maya@example.com".into(),
        city: "Vancouver".into(),
        orders: 1,
        spent_cents: 6_499,
        first_order_at: 10,
        last_order_at: 10,
        order_ids: vec!["ord_1".into()],
        notes: vec![],
        registered: false,
        phone: String::new(),
        addresses: vec![],
    }
}

/// One customer, for the CRM page.
pub fn customer_detail() -> QueryDecl {
    with_owner_params(query::<CustomerRow>("CustomerDetail")
        .get("/q/customers/{customer_id}")
        .summary("One customer: contact details, orders, lifetime spend and notes. A shopper only sees their own.")
        .by_key("customer_id")
        .live()
        .authorize(shopper_or_staff)
        .scope(scope_owner)
        .behaviors(|scenario| {
            vec![
                scenario("a customer with one order")
                    .given::<crate::customer::Customer>("cus_1", maya_purchase("ord_1", 6_499, 10))
                    .header(access::HDR_CUSTOMER, "cus_1")
                    .param("customer_id", "cus_1")
                    .then_row(maya_row(), "response status is 200"),
                scenario("an unknown customer")
                    .header(access::HDR_CUSTOMER, "cus_9")
                    .param("customer_id", "cus_9")
                    .then("response status is 404"),
                scenario("another customer's profile is refused")
                    .header(access::HDR_CUSTOMER, "cus_1")
                    .param("customer_id", "cus_9")
                    .then("response status is 403"),
                scenario("a stranger is refused")
                    .param("customer_id", "cus_1")
                    .then("response status is 401"),
            ]
        })
        .into())
}

/// Every customer: search, sort by `spent`, `orders` or `last`, pages of 10.
pub fn customers() -> QueryDecl {
    QueryDecl::new("Customers")
        .authorize(Arc::new(require_office))
        .route("/q/customers")
        .doc("Every customer: search by name, email or city; sort by `name`, `orders`, `spent` or `last` (latest order); pages of 10.")
        .optional_param("q")
        .optional_param("sort")
        .optional_param("dir")
        .optional_param("page")
        .select(|rows: &BTreeMap<String, CustomerRow>, params| {
            let q = text(params, "q");
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(_, r)| q.as_deref().is_none_or(|q| matches(&[&r.name, &r.email, &r.city], q)))
                .map(|(id, r)| Keyed::new(id.clone(), r.clone()))
                .collect();
            match text(params, "sort").as_deref() {
                Some("orders") => out.sort_by_key(|c| c.row.orders),
                Some("spent") => out.sort_by_key(|c| c.row.spent_cents),
                Some("last") => out.sort_by_key(|c| c.row.last_order_at),
                _ => out.sort_by(|a, b| a.row.name.cmp(&b.row.name)),
            }
            if desc(text(params, "dir").as_deref()) {
                out.reverse();
            }
            Ok(Page::of(out, page_param(params)))
        })
        .scenario(
            office("biggest spender first")
                .given("Customer", "cus_1", maya_purchase("ord_1", 6_499, 10))
                .given("Customer", "cus_2", CustomerEvent::from(PurchaseRecorded { order_id: "ord_2".into(), name: "Ravi Patel".into(), email: "ravi@example.com".into(), city: "Surrey".into(), total_cents: 9_000, at_ms: 20 }))
                .params(json!({"sort": "spent", "dir": "desc"}))
                .expect(Page {
                    items: vec![
                        Keyed::new("cus_2", CustomerRow { name: "Ravi Patel".into(), email: "ravi@example.com".into(), city: "Surrey".into(), spent_cents: 9_000, first_order_at: 20, last_order_at: 20, order_ids: vec!["ord_2".into()], ..maya_row() }),
                        Keyed::new("cus_1", maya_row()),
                    ],
                    page: 1,
                    pages: 1,
                    total: 2,
                }),
        )
        .scenario(
            office("search by city")
                .given("Customer", "cus_1", maya_purchase("ord_1", 6_499, 10))
                .given("Customer", "cus_1", CustomerEvent::from(NoteAdded { body: "VIP".into(), author: "Sam".into(), at_ms: 11 }))
                .params(json!({"q": "vancouver"}))
                .expect(Page {
                    items: vec![Keyed::new("cus_1", CustomerRow { notes: vec![crate::views::Note { body: "VIP".into(), author: "Sam".into(), at_ms: 11 }], ..maya_row() })],
                    page: 1,
                    pages: 1,
                    total: 1,
                }),
        )
        .scenario(refused("a stranger cannot list customers"))
}

/// A follow-up in a list, with whether it is late.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FollowUpItem {
    /// Follow-up id.
    pub id: String,
    /// The follow-up.
    #[serde(flatten)]
    pub row: FollowUpRow,
    /// Open and due before `today`.
    pub overdue: bool,
}

/// Follow-ups: open ones first by due date, then done ones. Optional `customer_id`; `today`
/// (`YYYY-MM-DD`) marks the late ones.
pub fn follow_ups() -> QueryDecl {
    QueryDecl::new("FollowUps")
        .authorize(Arc::new(require_office))
        .route("/q/follow-ups")
        .doc("Follow-ups, open first by due date, then done; optionally one customer's. Open ones due before `today` (YYYY-MM-DD) are overdue.")
        .optional_param("customer_id")
        .optional_param("today")
        .live()
        .select(|rows: &BTreeMap<String, FollowUpRow>, params| {
            let customer = text(params, "customer_id");
            let today = text(params, "today").unwrap_or_default();
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(_, r)| customer.as_deref().is_none_or(|c| r.customer_id == c))
                .map(|(id, r)| FollowUpItem { id: id.clone(), overdue: !r.done && !today.is_empty() && r.due_on < today, row: r.clone() })
                .collect();
            out.sort_by(|a, b| a.row.done.cmp(&b.row.done).then(a.row.due_on.cmp(&b.row.due_on)));
            Ok(out)
        })
        .scenario(
            office("open first, the late one flagged")
                .given("FollowUp", "fu_1", FollowUpEvent::from(Scheduled { customer_id: "cus_1".into(), due_on: "2026-12-01".into(), note: "Call".into(), owner: "Sam".into() }))
                .given("FollowUp", "fu_1", FollowUpEvent::from(Completed { outcome: "Done".into(), at_ms: 1 }))
                .given("FollowUp", "fu_2", FollowUpEvent::from(Scheduled { customer_id: "cus_1".into(), due_on: "2026-12-10".into(), note: "Email".into(), owner: "Sam".into() }))
                .given("FollowUp", "fu_3", FollowUpEvent::from(Scheduled { customer_id: "cus_1".into(), due_on: "2026-12-02".into(), note: "Visit".into(), owner: "Sam".into() }))
                .params(json!({"today": "2026-12-05"}))
                .expect(vec![
                    FollowUpItem { id: "fu_3".into(), overdue: true, row: FollowUpRow { customer_id: "cus_1".into(), due_on: "2026-12-02".into(), note: "Visit".into(), owner: "Sam".into(), done: false, outcome: String::new() } },
                    FollowUpItem { id: "fu_2".into(), overdue: false, row: FollowUpRow { customer_id: "cus_1".into(), due_on: "2026-12-10".into(), note: "Email".into(), owner: "Sam".into(), done: false, outcome: String::new() } },
                    FollowUpItem { id: "fu_1".into(), overdue: false, row: FollowUpRow { customer_id: "cus_1".into(), due_on: "2026-12-01".into(), note: "Call".into(), owner: "Sam".into(), done: true, outcome: "Done".into() } },
                ]),
        )
        .scenario(refused("a stranger cannot list follow-ups"))
}
