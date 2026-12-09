//! Catalog queries: one product, its movements, history and variants; the shop catalog and best sellers; inventory and the reorder queue.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::json;
use triad_core::blocks::query;
use triad_core::prelude::*;
use triad_core::{QueryDecl, QueryScenario};

use triad_core::blocks::Problem;
use triad_core::query::HeaderView;

use crate::access;
use crate::product::{Archived, Listed, PriceChanged, ProductEvent, ReorderPointChanged};
use crate::shared::Category;
use crate::views::{CatalogRow, PriceEntry, ProductHistory, StockEntry};

use super::{
    Keyed, Page, desc, listed, matches, number, office, page_param, refused, require_office,
    restocked, row, sold, text, three_products,
};

/// One product, for its page.
pub fn product_detail() -> QueryDecl {
    query::<CatalogRow>("ProductDetail")
        .get("/q/products/{sku}")
        .summary("One product: listing, price, stock and recent movements.")
        .by_key("sku")
        .live()
        .behaviors(|scenario| {
            vec![
                scenario("a listed product")
                    .given::<crate::product::Product>(
                        "DOG-1",
                        listed("Salmon Kibble", Category::Dog, 6_499),
                    )
                    .given::<crate::product::Product>("DOG-1", restocked(20))
                    .param("sku", "DOG-1")
                    .then_row(
                        row("Salmon Kibble", Category::Dog, 6_499, 20),
                        "response status is 200",
                    ),
                scenario("an unknown product")
                    .param("sku", "NOPE")
                    .then("response status is 404"),
            ]
        })
        .into()
}

/// One product's stock movements, for the back office. Live: a delivery received from a
/// supplier shows up as it lands. The same row as `ProductDetail`, on its own live route.
pub fn product_movements() -> QueryDecl {
    // region: tour-movements-query
    query::<CatalogRow>("ProductMovements")
        .get("/q/products/{sku}/movements")
        .summary("One product's recent stock movements: sales, restocks and receipts.")
        .by_key("sku")
        .live()
        // endregion
        .behaviors(|scenario| {
            vec![
                scenario("a restocked product")
                    .given::<crate::product::Product>(
                        "DOG-1",
                        listed("Salmon Kibble", Category::Dog, 6_499),
                    )
                    .given::<crate::product::Product>("DOG-1", restocked(20))
                    .param("sku", "DOG-1")
                    .then_row(
                        row("Salmon Kibble", Category::Dog, 6_499, 20),
                        "response status is 200",
                    ),
                scenario("an unknown product")
                    .param("sku", "NOPE")
                    .then("response status is 404"),
            ]
        })
        .into()
}

fn sees_stock(headers: &HeaderView) -> Result<(), Problem> {
    access::require_role(headers, &[access::Role::Admin, access::Role::Ops]).map(|_| ())
}

/// One product's full stock and price history, for its back-office page. Admin and ops only.
pub fn product_history() -> QueryDecl {
    let declaration: QueryDecl = query::<ProductHistory>("ProductHistory")
        .get("/q/products/{sku}/history")
        .summary("One product's every on-hand change and every price, with who and when.")
        .by_key("sku")
        .live()
        .authorize(sees_stock)
        .behaviors(|scenario| {
            vec![
                scenario("a priced and restocked product")
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(Listed {
                            name: "Salmon Kibble".into(),
                            price_cents: 6_499,
                            by: "Sam Rivera".into(),
                            ..Listed::default()
                        }),
                    )
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(PriceChanged {
                            price_cents: 5_999,
                            previous_cents: 6_499,
                            by: "Sam Rivera".into(),
                            at_ms: 7,
                        }),
                    )
                    .given::<crate::product::Product>("DOG-1", restocked(4))
                    .header(access::HDR_ROLE, "ops")
                    .header(access::HDR_STAFF, "staff_riley")
                    .param("sku", "DOG-1")
                    .then_row(
                        ProductHistory {
                            on_hand: 4,
                            stock: vec![StockEntry {
                                kind: "Received".into(),
                                change: 4,
                                on_hand_after: 4,
                                reference: "opening stock".into(),
                                ..StockEntry::default()
                            }],
                            prices: vec![
                                PriceEntry {
                                    price_cents: 6_499,
                                    previous_cents: None,
                                    by: "Sam Rivera".into(),
                                    at_ms: 0,
                                },
                                PriceEntry {
                                    price_cents: 5_999,
                                    previous_cents: Some(6_499),
                                    by: "Sam Rivera".into(),
                                    at_ms: 7,
                                },
                            ],
                        },
                        "response status is 200",
                    ),
                scenario("an unknown product")
                    .header(access::HDR_ROLE, "ops")
                    .header(access::HDR_STAFF, "staff_riley")
                    .param("sku", "NOPE")
                    .then("response status is 404"),
                scenario("a shopper is refused")
                    .header(access::HDR_CUSTOMER, "cus_maya")
                    .param("sku", "DOG-1")
                    .then("response status is 401"),
            ]
        })
        .into();
    declaration.optional_param("page")
}

/// The variants of a product on sale: every SKU grouped under the same parent, the parent
/// included, cheapest first. The shop's product page links them as "Other sizes".
pub fn variants() -> QueryDecl {
    QueryDecl::new("Variants")
        .route("/q/variants")
        .doc("Products on sale in the same group as `sku` (its parent and the parent's variants), cheapest first.")
        .param("sku")
        .select(|rows: &BTreeMap<String, CatalogRow>, params| {
            let sku = text(params, "sku").unwrap_or_default();
            let Some(this) = rows.get(&sku) else {
                return Ok(Vec::new());
            };
            let group = this.group(&sku).to_owned();
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(id, r)| r.on_sale() && r.group(id) == group)
                .map(|(id, r)| Keyed::new(id.clone(), r.clone()))
                .collect();
            out.sort_by(|a, b| a.row.price_cents.cmp(&b.row.price_cents).then(a.id.cmp(&b.id)));
            Ok(out)
        })
        .scenario(
            three_products(QueryScenario::new("a 6 kg bag next to the 12 kg"))
                .given(
                    "Product",
                    "DOG-1-6KG",
                    ProductEvent::from(Listed {
                        name: "Salmon Kibble 6 kg".into(),
                        price_cents: 3_699,
                        reorder_point: 5,
                        supplier_id: "sup-northwood".into(),
                        variant_of: Some("DOG-1".into()),
                        ..Listed::default()
                    }),
                )
                .given("Product", "DOG-1-6KG", restocked(8))
                .params(json!({"sku": "DOG-1"}))
                .expect(vec![
                    Keyed::new(
                        "DOG-1-6KG",
                        CatalogRow {
                            variant_of: Some("DOG-1".into()),
                            ..row("Salmon Kibble 6 kg", Category::Dog, 3_699, 8)
                        },
                    ),
                    Keyed::new("DOG-1", row("Salmon Kibble", Category::Dog, 6_499, 20)),
                ]),
        )
}

/// How the catalog is sorted.
fn sort_catalog(rows: &mut [Keyed<CatalogRow>], sort: Option<&str>) {
    match sort {
        Some("price_asc") => rows.sort_by_key(|r| r.row.price_cents),
        Some("price_desc") => rows.sort_by_key(|r| std::cmp::Reverse(r.row.price_cents)),
        Some("name") => rows.sort_by(|a, b| a.row.name.cmp(&b.row.name)),
        // Featured: best sellers first, then in stock, then by name.
        _ => rows.sort_by(|a, b| {
            b.row
                .sold
                .cmp(&a.row.sold)
                .then((b.row.available() > 0).cmp(&(a.row.available() > 0)))
                .then(a.row.name.cmp(&b.row.name))
        }),
    }
}

/// The shop's product grid: optional category slug, search text and sort.
pub fn catalog() -> QueryDecl {
    QueryDecl::new("Catalog").live()
        .route("/q/catalog")
        .doc("Listed products, filtered by category slug and search text, sorted by featured, price or name.")
        .optional_param("category")
        .optional_param("q")
        .optional_param("sort")
        .select(|rows: &BTreeMap<String, CatalogRow>, params| {
            let category = text(params, "category").and_then(|c| Category::from_slug(&c));
            let q = text(params, "q");
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(_, r)| r.on_sale())
                .filter(|(_, r)| category.is_none_or(|c| r.category == c))
                .filter(|(sku, r)| q.as_deref().is_none_or(|q| matches(&[&r.name, sku, &r.description], q)))
                .map(|(sku, r)| Keyed::new(sku.clone(), r.clone()))
                .collect();
            sort_catalog(&mut out, text(params, "sort").as_deref());
            Ok(out)
        })
        .scenario(
            three_products(QueryScenario::new("dog products by price"))
                .params(json!({"category": "dog", "sort": "price_asc"}))
                .expect(vec![
                    Keyed::new("DOG-2", row("Rope Toy", Category::Dog, 899, 12)),
                    Keyed::new("DOG-1", row("Salmon Kibble", Category::Dog, 6_499, 20)),
                ]),
        )
        .scenario(
            three_products(QueryScenario::new("search by name"))
                .params(json!({"q": "feather"}))
                .expect(vec![Keyed::new("CAT-1", row("Feather Wand", Category::Cat, 1_299, 3))]),
        )
        .scenario(
            three_products(QueryScenario::new("an archived product leaves the shop"))
                .given("Product", "DOG-2", ProductEvent::from(Archived::default()))
                .params(json!({"category": "dog"}))
                .expect(vec![Keyed::new("DOG-1", row("Salmon Kibble", Category::Dog, 6_499, 20))]),
        )
        .scenario(
            three_products(QueryScenario::new("a newly listed product is in the shop"))
                .given("Product", "FISH-9", listed("Reef Flakes", Category::Fish, 799))
                .given("Product", "FISH-9", restocked(6))
                .params(json!({"category": "fish"}))
                .expect(vec![Keyed::new("FISH-9", row("Reef Flakes", Category::Fish, 799, 6))]),
        )
}

/// The best sellers for the home page: most units sold, `limit` of them (4 by default).
pub fn best_sellers() -> QueryDecl {
    QueryDecl::new("BestSellers")
        .route("/q/best-sellers")
        .doc("The products with the most units sold, best first; `limit` of them, 4 by default.")
        .optional_param("limit")
        .select(|rows: &BTreeMap<String, CatalogRow>, params| {
            let limit = number(params, "limit")
                .and_then(|n| usize::try_from(n).ok())
                .unwrap_or(4);
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(_, r)| r.on_sale())
                .map(|(sku, r)| Keyed::new(sku.clone(), r.clone()))
                .collect();
            out.sort_by(|a, b| {
                b.row
                    .sold
                    .cmp(&a.row.sold)
                    .then(a.row.name.cmp(&b.row.name))
            });
            out.truncate(limit);
            Ok(out)
        })
        .scenario(
            three_products(QueryScenario::new("the top seller first"))
                .given("Product", "CAT-1", sold(2, 1_299))
                .params(json!({"limit": "2"}))
                .expect(vec![
                    Keyed::new(
                        "CAT-1",
                        CatalogRow {
                            on_hand: 1,
                            sold: 2,
                            revenue_cents: 2_598,
                            movements: vec![
                                crate::views::Movement {
                                    kind: "Restocked".into(),
                                    qty: 3,
                                    reference: "opening stock".into(),
                                },
                                crate::views::Movement {
                                    kind: "Sold".into(),
                                    qty: 2,
                                    reference: "ord_1".into(),
                                },
                            ]
                            .into(),
                            ..row("Feather Wand", Category::Cat, 1_299, 3)
                        },
                    ),
                    Keyed::new("DOG-2", row("Rope Toy", Category::Dog, 899, 12)),
                ]),
        )
}

/// The inventory table: search, a low-stock filter, sort and page.
pub fn inventory() -> QueryDecl {
    QueryDecl::new("Inventory")
        .authorize(Arc::new(require_office))
        .route("/q/inventory")
        .doc("Every product with stock figures: search by SKU or name, `status` = `listed`, `low` (at or below the reorder point) or `archived` (`low=true` still works), sort by `sku`, `name`, `available` or `sold`; pages of 10.")
        .optional_param("q")
        .optional_param("low")
        .optional_param("status")
        .optional_param("sort")
        .optional_param("dir")
        .optional_param("page")
        .live()
        .select(|rows: &BTreeMap<String, CatalogRow>, params| {
            let q = text(params, "q");
            let status = text(params, "status")
                .or_else(|| (text(params, "low").as_deref() == Some("true")).then(|| "low".into()));
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(_, r)| !r.name.is_empty())
                .filter(|(_, r)| match status.as_deref() {
                    Some("low") => r.low(),
                    Some("listed") => !r.archived,
                    Some("archived") => r.archived,
                    _ => true,
                })
                .filter(|(sku, r)| q.as_deref().is_none_or(|q| matches(&[sku, &r.name], q)))
                .map(|(sku, r)| Keyed::new(sku.clone(), r.clone()))
                .collect();
            match text(params, "sort").as_deref() {
                Some("name") => out.sort_by(|a, b| a.row.name.cmp(&b.row.name)),
                Some("available") => out.sort_by_key(|r| r.row.available()),
                Some("sold") => out.sort_by_key(|r| r.row.sold),
                _ => {}
            }
            if desc(text(params, "dir").as_deref()) {
                out.reverse();
            }
            Ok(Page::of(out, page_param(params)))
        })
        .scenario(
            three_products(office("low stock only"))
                .params(json!({"low": "true"}))
                .expect(Page { items: vec![Keyed::new("CAT-1", row("Feather Wand", Category::Cat, 1_299, 3))], page: 1, pages: 1, total: 1 }),
        )
        .scenario(
            three_products(office("sorted by available, most first"))
                .params(json!({"sort": "available", "dir": "desc"}))
                .expect(Page {
                    items: vec![
                        Keyed::new("DOG-1", row("Salmon Kibble", Category::Dog, 6_499, 20)),
                        Keyed::new("DOG-2", row("Rope Toy", Category::Dog, 899, 12)),
                        Keyed::new("CAT-1", row("Feather Wand", Category::Cat, 1_299, 3)),
                    ],
                    page: 1,
                    pages: 1,
                    total: 3,
                }),
        )
        .scenario(
            three_products(office("archived products only"))
                .given("Product", "DOG-2", ProductEvent::from(Archived::default()))
                .params(json!({"status": "archived"}))
                .expect(Page {
                    items: vec![Keyed::new(
                        "DOG-2",
                        CatalogRow { archived: true, ..row("Rope Toy", Category::Dog, 899, 12) },
                    )],
                    page: 1,
                    pages: 1,
                    total: 1,
                }),
        )
        .scenario(
            three_products(office("a raised reorder point makes a product low"))
                .given(
                    "Product",
                    "DOG-2",
                    ProductEvent::from(ReorderPointChanged { reorder_point: 12, previous: 5, ..ReorderPointChanged::default() }),
                )
                .params(json!({"status": "low"}))
                .expect(Page {
                    items: vec![
                        Keyed::new("CAT-1", row("Feather Wand", Category::Cat, 1_299, 3)),
                        Keyed::new("DOG-2", CatalogRow { reorder_point: 12, ..row("Rope Toy", Category::Dog, 899, 12) }),
                    ],
                    page: 1,
                    pages: 1,
                    total: 2,
                }),
        )
        .scenario(refused("a stranger cannot list inventory"))
}

/// A product to reorder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Reorder {
    /// SKU.
    pub sku: String,
    /// Name.
    pub name: String,
    /// Units a cart can take.
    pub available: u32,
    /// Reorder point.
    pub reorder_point: u32,
    /// Suggested units: back to three times the reorder point.
    pub suggested: u32,
    /// Usual supplier.
    pub supplier_id: String,
}

/// Products at or below their reorder point, emptiest first.
pub fn reorder_queue() -> QueryDecl {
    QueryDecl::new("ReorderQueue")
        .authorize(Arc::new(require_office))
        .route("/q/reorder-queue")
        .doc("Products at or below their reorder point, emptiest first, with a suggested quantity.")
        .live()
        .select(|rows: &BTreeMap<String, CatalogRow>, _| {
            let mut out: Vec<_> = rows
                .iter()
                .filter(|(_, r)| !r.name.is_empty() && r.low())
                .map(|(sku, r)| Reorder {
                    sku: sku.clone(),
                    name: r.name.clone(),
                    available: r.available(),
                    reorder_point: r.reorder_point,
                    suggested: (r.reorder_point * 3).saturating_sub(r.available()).max(1),
                    supplier_id: r.supplier_id.clone(),
                })
                .collect();
            out.sort_by(|a, b| a.available.cmp(&b.available).then(a.sku.cmp(&b.sku)));
            Ok(out)
        })
        .scenario(
            three_products(office("the low product, with a suggestion"))
                .params(json!({}))
                .expect(vec![Reorder {
                    sku: "CAT-1".into(),
                    name: "Feather Wand".into(),
                    available: 3,
                    reorder_point: 5,
                    suggested: 12,
                    supplier_id: "sup-northwood".into(),
                }]),
        )
        .scenario(
            three_products(office("a changed reorder point is used at once"))
                .given(
                    "Product",
                    "DOG-2",
                    ProductEvent::from(ReorderPointChanged {
                        reorder_point: 15,
                        previous: 5,
                        ..ReorderPointChanged::default()
                    }),
                )
                .given("Product", "CAT-1", ProductEvent::from(Archived::default()))
                .params(json!({}))
                .expect(vec![Reorder {
                    sku: "DOG-2".into(),
                    name: "Rope Toy".into(),
                    available: 12,
                    reorder_point: 15,
                    suggested: 33,
                    supplier_id: "sup-northwood".into(),
                }]),
        )
        .scenario(refused("a stranger cannot list the reorder queue"))
}
