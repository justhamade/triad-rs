//! Queries: what the pages read. Detail pages read one row by key; lists, the dashboard and the
//! funnel run a `select` over a projection's rows. Parameters arrive as strings from a query
//! string, so every number is parsed here and a bad one falls back to its default.
//!
//! One module per area. Pagination, parameter parsing, the auth checks and the shared test
//! fixtures live here; every query and summary type is re-exported, so the paths are unchanged.

use serde_json::{Map, Value};
use triad_core::prelude::*;
use triad_core::{QueryDecl, QueryScenario};

use triad_core::blocks::Problem;
use triad_core::query::{AuthFailure, HeaderView};

use crate::access;
use crate::product::{Committed, Listed, ProductEvent, Restocked};
use crate::shared::Category;
use crate::views::{CatalogRow, OrderRow};

mod catalog;
mod customer;
mod dashboard;
mod order;
mod purchasing;

pub use catalog::*;
pub use customer::*;
pub use dashboard::*;
pub use order::*;
pub use purchasing::*;

/// Rows per page in the back office tables.
pub const PAGE_SIZE: usize = 10;

/// A row with its key (the stream id: a SKU, an order id, a customer id).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Keyed<R> {
    /// The key.
    pub id: String,
    /// The row.
    #[serde(flatten)]
    pub row: R,
}

impl<R> Keyed<R> {
    /// A keyed row.
    pub fn new(id: impl Into<String>, row: R) -> Self {
        Self { id: id.into(), row }
    }
}

/// One page of a list.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Page<T> {
    /// The rows on this page.
    pub items: Vec<T>,
    /// This page, from 1.
    pub page: usize,
    /// How many pages.
    pub pages: usize,
    /// Rows across every page.
    pub total: usize,
}

impl<T> Page<T> {
    /// Cuts `all` to page `page` (from 1) of [`PAGE_SIZE`].
    #[must_use]
    pub fn of(all: Vec<T>, page: usize) -> Self {
        let total = all.len();
        let pages = total.div_ceil(PAGE_SIZE).max(1);
        let page = page.clamp(1, pages);
        let items = all
            .into_iter()
            .skip((page - 1) * PAGE_SIZE)
            .take(PAGE_SIZE)
            .collect();
        Self {
            items,
            page,
            pages,
            total,
        }
    }
}

/// A text parameter, if present and not blank.
#[must_use]
pub fn text(params: &Map<String, Value>, name: &str) -> Option<String> {
    match params.get(name)? {
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_owned()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// A number parameter, if present and parseable.
#[must_use]
pub fn number(params: &Map<String, Value>, name: &str) -> Option<i64> {
    match params.get(name)? {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn page_param(params: &Map<String, Value>) -> usize {
    number(params, "page")
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(1)
}

fn matches(haystack: &[&str], needle: &str) -> bool {
    let needle = needle.to_lowercase();
    haystack.iter().any(|h| h.to_lowercase().contains(&needle))
}

fn desc(dir: Option<&str>) -> bool {
    dir == Some("desc")
}

// ------------------------------------------------------------------------- shared fixtures

fn listed(name: &str, category: Category, price_cents: u64) -> ProductEvent {
    Listed {
        name: name.into(),
        category,
        price_cents,
        description: String::new(),
        reorder_point: 5,
        supplier_id: "sup-northwood".into(),
        ..Listed::default()
    }
    .into()
}

fn restocked(qty: u32) -> ProductEvent {
    Restocked {
        reference: "opening stock".into(),
        qty,
        ..Restocked::default()
    }
    .into()
}

fn sold(qty: u32, unit_cents: u64) -> ProductEvent {
    Committed {
        cart_id: "cart_1".into(),
        order_id: "ord_1".into(),
        qty,
        unit_cents,
        ..Committed::default()
    }
    .into()
}

fn row(name: &str, category: Category, price_cents: u64, on_hand: u32) -> CatalogRow {
    CatalogRow {
        name: name.into(),
        category,
        price_cents,
        reorder_point: 5,
        supplier_id: "sup-northwood".into(),
        on_hand,
        movements: vec![crate::views::Movement {
            kind: "Restocked".into(),
            qty: on_hand,
            reference: "opening stock".into(),
        }]
        .into(),
        ..CatalogRow::default()
    }
}

fn office_headers() -> Vec<(String, String)> {
    vec![
        (access::HDR_ROLE.into(), "support".into()),
        (access::HDR_STAFF.into(), "staff_jules".into()),
    ]
}

fn require_office(headers: &HeaderView) -> Result<(), AuthFailure> {
    access::require_staff(headers)
        .map(|_| ())
        .map_err(|problem| AuthFailure {
            status: problem.status,
            detail: problem.detail,
        })
}

fn office(name: &str) -> QueryScenario {
    QueryScenario::new(name).headers(office_headers())
}

fn refused(name: &str) -> QueryScenario {
    QueryScenario::new(name).phrases(vec!["response status is 401".into()])
}

fn three_products(q: QueryScenario) -> QueryScenario {
    q.given(
        "Product",
        "DOG-1",
        listed("Salmon Kibble", Category::Dog, 6_499),
    )
    .given("Product", "DOG-1", restocked(20))
    .given(
        "Product",
        "CAT-1",
        listed("Feather Wand", Category::Cat, 1_299),
    )
    .given("Product", "CAT-1", restocked(3))
    .given("Product", "DOG-2", listed("Rope Toy", Category::Dog, 899))
    .given("Product", "DOG-2", restocked(12))
}

/// The parameter `scope_owner` sets for a back-office session that may see any customer. A page
/// that subscribes to a live owner-scoped query must pass the same value, or the SSE patch misses.
pub const STAFF_PARAM: &str = "staff";
/// The value of [`STAFF_PARAM`].
pub const STAFF_MARK: &str = "1";
/// The parameter that names the customer a shopper may read.
pub const OWNER_PARAM: &str = "customer_id";

fn sees_shoppers(headers: &HeaderView) -> bool {
    access::role(headers).is_some_and(|role| role.sees_customers())
        && headers.get(access::HDR_STAFF).is_some()
}

fn shopper_or_staff(headers: &HeaderView) -> Result<(), Problem> {
    if sees_shoppers(headers) || access::customer(headers).is_some() {
        Ok(())
    } else {
        Err(access::sign_in())
    }
}

/// A shopper's id is forced from the session. A forged `customer_id` is refused. Staff who can
/// see customers are marked `staff=1` and may name any id.
fn scope_owner(
    headers: &HeaderView,
    params: &mut serde_json::Map<String, Value>,
) -> Result<(), Problem> {
    if sees_shoppers(headers) {
        params.insert(STAFF_PARAM.into(), Value::String(STAFF_MARK.into()));
        return Ok(());
    }
    let me = access::customer(headers).ok_or_else(access::sign_in)?;
    if let Some(asked) = params.get(OWNER_PARAM).and_then(Value::as_str) {
        if asked != me {
            return Err(access::forbidden("That account belongs to someone else."));
        }
    }
    params.insert(OWNER_PARAM.into(), Value::String(me.to_owned()));
    params.remove(STAFF_PARAM);
    Ok(())
}

fn owns_order(row: &OrderRow, params: &serde_json::Map<String, Value>) -> bool {
    if params.get(STAFF_PARAM).and_then(Value::as_str) == Some(STAFF_MARK) {
        return true;
    }
    match text(params, OWNER_PARAM).as_deref() {
        Some(id) => id == row.customer_id.as_str(),
        // HTTP scope always sets customer_id. An in-process read (the admin page) does not.
        None => true,
    }
}

/// Declares the parameters `scope_owner` writes, unless the query already has them (a query
/// keyed by `customer_id` does). The live route rejects an undeclared parameter, and the page
/// must pass the same values or the SSE patch misses.
fn with_owner_params(decl: QueryDecl) -> QueryDecl {
    [OWNER_PARAM, STAFF_PARAM]
        .into_iter()
        .fold(decl, |decl, name| {
            if decl.params().iter().any(|param| param.name == name) {
                decl
            } else {
                decl.optional_param(name)
            }
        })
}

/// Every query, for [`crate::app`].
#[must_use]
pub fn all() -> Vec<QueryDecl> {
    vec![
        product_detail(),
        product_movements(),
        product_history(),
        variants(),
        order_detail(),
        customer_detail(),
        purchase_order_detail(),
        catalog(),
        best_sellers(),
        order_history(),
        pending_payments(),
        orders(),
        inventory(),
        reorder_queue(),
        sales_by_category(),
        dashboard(),
        funnel(),
        customers(),
        follow_ups(),
        suppliers(),
        purchase_orders(),
    ]
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_page_past_the_end_shows_the_last_page() {
        let page = Page::of((0..25).collect::<Vec<_>>(), 9);
        assert_eq!(
            (page.page, page.pages, page.total, page.items.len()),
            (3, 3, 25, 5)
        );
    }

    #[test]
    fn parameters_parse_strings_and_numbers() {
        let params = json!({"a": "12", "b": 7, "c": " ", "d": "x"});
        let params = params.as_object().cloned().unwrap_or_default();
        assert_eq!(number(&params, "a"), Some(12));
        assert_eq!(number(&params, "b"), Some(7));
        assert_eq!(text(&params, "c"), None);
        assert_eq!(number(&params, "d"), None);
    }
}
