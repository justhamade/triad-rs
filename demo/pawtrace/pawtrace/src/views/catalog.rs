//! Catalog: one row per product (stock, sales, movements) and its price and stock history.

use std::collections::VecDeque;

use triad_core::blocks::{Projection, projection};
use triad_core::prelude::*;

use crate::product::{
    AdjustReason, Archived, Committed, Listed, ListingEdited, PriceChanged, ProductEvent, Released,
    ReorderPointChanged, Reserved, Restocked, StockAdjusted,
};
use crate::shared::Category;

/// Movements kept on a catalog row, newest last.
pub const MOVEMENTS_KEPT: usize = 8;

// ------------------------------------------------------------------------------- catalog

/// One stock movement, for the product page and the back office.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Movement {
    /// `Restocked`, `Damage`, `Count`, `Return`, `Reserved`, `Released` or `Sold`.
    pub kind: String,
    /// Units (an adjustment's size, whichever way it went).
    pub qty: u32,
    /// Purchase order, cart, order or adjustment note.
    pub reference: String,
}

/// A product as the shop and the back office show it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CatalogRow {
    /// Name.
    pub name: String,
    /// Category.
    pub category: Category,
    /// Price in cents.
    pub price_cents: u64,
    /// One paragraph.
    pub description: String,
    /// Reorder at or below this many available.
    pub reorder_point: u32,
    /// Usual supplier.
    pub supplier_id: String,
    /// Units in the warehouse.
    pub on_hand: u32,
    /// Units held for carts.
    pub reserved: u32,
    /// Units sold.
    pub sold: u32,
    /// Revenue, in cents.
    pub revenue_cents: u64,
    /// The latest movements, newest last, at most [`MOVEMENTS_KEPT`].
    pub movements: VecDeque<Movement>,
    /// Taken off sale: hidden from the shop, the reorder queue and new carts.
    #[serde(default)]
    pub archived: bool,
    /// Static image paths, the first is the main one.
    #[serde(default)]
    pub images: Vec<String>,
    /// The SKU this one is a variant of.
    #[serde(default)]
    pub variant_of: Option<String>,
}

impl CatalogRow {
    /// Units a cart can still take.
    #[must_use]
    pub fn available(&self) -> u32 {
        self.on_hand.saturating_sub(self.reserved)
    }

    /// At or below the reorder point (never, once archived: it is not reordered).
    #[must_use]
    pub fn low(&self) -> bool {
        !self.archived && self.available() <= self.reorder_point
    }

    /// Listed and on sale: what the shop shows.
    #[must_use]
    pub fn on_sale(&self) -> bool {
        !self.name.is_empty() && !self.archived
    }

    /// The SKU this row's variants group under: its parent, or itself.
    #[must_use]
    pub fn group<'a>(&'a self, sku: &'a str) -> &'a str {
        self.variant_of.as_deref().unwrap_or(sku)
    }

    fn moved(&mut self, kind: &str, qty: u32, reference: &str) {
        if self.movements.len() == MOVEMENTS_KEPT {
            self.movements.pop_front();
        }
        self.movements.push_back(Movement {
            kind: kind.into(),
            qty,
            reference: reference.into(),
        });
    }
}

fn kibble_listed() -> ProductEvent {
    Listed {
        name: "Trailhead Salmon Kibble 12 kg".into(),
        category: Category::Dog,
        price_cents: 6_499,
        description: "Wild salmon first.".into(),
        reorder_point: 10,
        supplier_id: "sup-northwood".into(),
        ..Listed::default()
    }
    .into()
}

/// One row per product: listing, stock, sales and recent movements.
pub fn catalog_view() -> Projection<CatalogRow> {
    projection::<CatalogRow>("CatalogView")
        // 3: #115 made movements a capped VecDeque and reworded its doc. The JSON is the same,
        // but the schema hash changed, and a changed hash needs a new version to rebuild.
        .version(3)
        .doc("One row per product: listing, price, stock on hand and held, units sold and revenue.")
        .lifecycle(Lifecycle::Background)
        .on::<Listed, _>(|row, e| {
            row.name.clone_from(&e.name);
            row.category = e.category;
            row.price_cents = e.price_cents;
            row.description.clone_from(&e.description);
            row.reorder_point = e.reorder_point;
            row.supplier_id.clone_from(&e.supplier_id);
            row.images.clone_from(&e.images);
            row.variant_of.clone_from(&e.variant_of);
        })
        .on::<ListingEdited, _>(|row, e| {
            row.name.clone_from(&e.name);
            row.category = e.category;
            row.description.clone_from(&e.description);
            row.supplier_id.clone_from(&e.supplier_id);
            row.images.clone_from(&e.images);
        })
        .on::<Archived, _>(|row, _| row.archived = true)
        .on::<PriceChanged, _>(|row, e| row.price_cents = e.price_cents)
        .on::<ReorderPointChanged, _>(|row, e| row.reorder_point = e.reorder_point)
        .on::<StockAdjusted, _>(|row, e| {
            row.on_hand = e.on_hand_after;
            row.moved(e.reason.as_str(), e.change.unsigned_abs(), &e.note);
        })
        // region: tour-catalog-fold
        .on::<Restocked, _>(|row, e| {
            row.on_hand = row.on_hand.saturating_add(e.qty);
            row.moved("Restocked", e.qty, &e.reference);
        })
        .on::<Reserved, _>(|row, e| {
            row.reserved = row.reserved.saturating_add(e.qty);
            row.moved("Reserved", e.qty, &e.cart_id);
        })
        .on::<Released, _>(|row, e| {
            row.reserved = row.reserved.saturating_sub(e.qty);
            row.moved("Released", e.qty, &e.cart_id);
        })
        .on::<Committed, _>(|row, e| {
            row.reserved = row.reserved.saturating_sub(e.qty);
            row.on_hand = row.on_hand.saturating_sub(e.qty);
            row.sold = row.sold.saturating_add(e.qty);
            row.revenue_cents = row
                .revenue_cents
                .saturating_add(e.unit_cents * u64::from(e.qty));
            row.moved("Sold", e.qty, &e.order_id);
        })
        // endregion
        .behaviors(|scenario| {
            let restocked: ProductEvent = Restocked {
                reference: "opening stock".into(),
                qty: 10,
                ..Restocked::default()
            }
            .into();
            let reserved: ProductEvent = Reserved {
                cart_id: "cart_1".into(),
                qty: 2,
                name: "Kibble".into(),
                unit_cents: 6_499,
            }
            .into();
            vec![
                scenario("a listed product with stock, held and sold")
                    .given::<crate::product::Product>("DOG-1", kibble_listed())
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(PriceChanged {
                            price_cents: 5_999,
                            previous_cents: 6_499,
                            ..PriceChanged::default()
                        }),
                    )
                    .given::<crate::product::Product>("DOG-1", restocked.clone())
                    .given::<crate::product::Product>("DOG-1", reserved)
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(Released {
                            cart_id: "cart_1".into(),
                            qty: 1,
                        }),
                    )
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(Committed {
                            cart_id: "cart_1".into(),
                            order_id: "ord_1".into(),
                            qty: 1,
                            unit_cents: 5_999,
                            ..Committed::default()
                        }),
                    )
                    .then_row(
                        "DOG-1",
                        CatalogRow {
                            name: "Trailhead Salmon Kibble 12 kg".into(),
                            category: Category::Dog,
                            price_cents: 5_999,
                            description: "Wild salmon first.".into(),
                            reorder_point: 10,
                            supplier_id: "sup-northwood".into(),
                            on_hand: 9,
                            reserved: 0,
                            sold: 1,
                            revenue_cents: 5_999,
                            movements: vec![
                                Movement {
                                    kind: "Restocked".into(),
                                    qty: 10,
                                    reference: "opening stock".into(),
                                },
                                Movement {
                                    kind: "Reserved".into(),
                                    qty: 2,
                                    reference: "cart_1".into(),
                                },
                                Movement {
                                    kind: "Released".into(),
                                    qty: 1,
                                    reference: "cart_1".into(),
                                },
                                Movement {
                                    kind: "Sold".into(),
                                    qty: 1,
                                    reference: "ord_1".into(),
                                },
                            ]
                            .into(),
                            ..CatalogRow::default()
                        },
                    ),
                {
                    // Ten deliveries: the row keeps the newest eight, oldest first.
                    let mut ten = scenario("only the newest eight movements are kept")
                        .given::<crate::product::Product>("DOG-1", kibble_listed());
                    for n in 1..=10 {
                        ten = ten.given::<crate::product::Product>(
                            "DOG-1",
                            ProductEvent::from(Restocked {
                                reference: format!("PO-{n}"),
                                qty: 1,
                                ..Restocked::default()
                            }),
                        );
                    }
                    ten.then_row(
                        "DOG-1",
                        CatalogRow {
                            name: "Trailhead Salmon Kibble 12 kg".into(),
                            category: Category::Dog,
                            price_cents: 6_499,
                            description: "Wild salmon first.".into(),
                            reorder_point: 10,
                            supplier_id: "sup-northwood".into(),
                            on_hand: 10,
                            movements: (3..=10)
                                .map(|n| Movement {
                                    kind: "Restocked".into(),
                                    qty: 1,
                                    reference: format!("PO-{n}"),
                                })
                                .collect(),
                            ..CatalogRow::default()
                        },
                    )
                },
                scenario("an edited, recounted, re-pointed and archived product")
                    .given::<crate::product::Product>("DOG-1", kibble_listed())
                    .given::<crate::product::Product>("DOG-1", restocked)
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(ListingEdited {
                            name: "Salmon Kibble 12 kg".into(),
                            category: Category::Dog,
                            description: "Now with oats.".into(),
                            supplier_id: "sup-trailhead".into(),
                            images: vec!["/assets/products/DOG-1.webp".into()],
                            ..ListingEdited::default()
                        }),
                    )
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(StockAdjusted {
                            reason: AdjustReason::Damage,
                            change: -2,
                            on_hand_after: 8,
                            note: "torn bags".into(),
                            ..StockAdjusted::default()
                        }),
                    )
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(ReorderPointChanged {
                            reorder_point: 8,
                            previous: 10,
                            ..ReorderPointChanged::default()
                        }),
                    )
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(Archived::default()),
                    )
                    .then_row(
                        "DOG-1",
                        CatalogRow {
                            name: "Salmon Kibble 12 kg".into(),
                            category: Category::Dog,
                            price_cents: 6_499,
                            description: "Now with oats.".into(),
                            reorder_point: 8,
                            supplier_id: "sup-trailhead".into(),
                            on_hand: 8,
                            movements: vec![
                                Movement {
                                    kind: "Restocked".into(),
                                    qty: 10,
                                    reference: "opening stock".into(),
                                },
                                Movement {
                                    kind: "Damage".into(),
                                    qty: 2,
                                    reference: "torn bags".into(),
                                },
                            ]
                            .into(),
                            archived: true,
                            images: vec!["/assets/products/DOG-1.webp".into()],
                            ..CatalogRow::default()
                        },
                    ),
            ]
        })
}

triad_core::bind_projection!(CatalogRow, "CatalogView", 3);

// ------------------------------------------------------------------------ product history

/// One change to a product's on-hand stock.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StockEntry {
    /// `Received`, `Damage`, `Count`, `Return` or `Sold`.
    pub kind: String,
    /// Units added (positive) or taken away (negative).
    pub change: i64,
    /// On hand afterwards.
    pub on_hand_after: u32,
    /// Purchase order, delivery note, adjustment note or order.
    pub reference: String,
    /// Who (`ctx.actor`); `checkout` for a sale.
    pub by: String,
    /// When.
    pub at_ms: i64,
}

/// One price a product has had.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PriceEntry {
    /// Price in cents from this point.
    pub price_cents: u64,
    /// The price before; none for the listing price.
    pub previous_cents: Option<u64>,
    /// Who.
    pub by: String,
    /// When.
    pub at_ms: i64,
}

/// A product's full stock and price history, oldest first, folded from its events. Cart holds
/// do not change on hand, so they are not here; the catalog row keeps the latest of those.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ProductHistory {
    /// On hand after the last entry.
    pub on_hand: u32,
    /// Every change to on hand.
    pub stock: Vec<StockEntry>,
    /// Every price, starting with the listing price.
    pub prices: Vec<PriceEntry>,
}

impl ProductHistory {
    fn stock(&mut self, kind: &str, change: i64, reference: &str, by: &str, at_ms: i64) {
        let after = (i64::from(self.on_hand) + change).clamp(0, i64::from(u32::MAX));
        self.on_hand = u32::try_from(after).unwrap_or(0);
        self.stock.push(StockEntry {
            kind: kind.into(),
            change,
            on_hand_after: self.on_hand,
            reference: reference.into(),
            by: by.into(),
            at_ms,
        });
    }
}

/// One row per product: every on-hand change and every price, with who and when.
pub fn product_history_view() -> Projection<ProductHistory> {
    projection::<ProductHistory>("ProductHistoryView")
        .doc("One row per product: every change to on hand (received, adjusted, sold) and every price, each with who and when.")
        .lifecycle(Lifecycle::Background)
        .on::<Listed, _>(|row, e| {
            row.prices.push(PriceEntry {
                price_cents: e.price_cents,
                previous_cents: None,
                by: e.by.clone(),
                at_ms: e.at_ms,
            });
        })
        .on::<PriceChanged, _>(|row, e| {
            row.prices.push(PriceEntry {
                price_cents: e.price_cents,
                previous_cents: Some(e.previous_cents),
                by: e.by.clone(),
                at_ms: e.at_ms,
            });
        })
        .on::<Restocked, _>(|row, e| {
            row.stock("Received", i64::from(e.qty), &e.reference, &e.by, e.at_ms);
        })
        .on::<StockAdjusted, _>(|row, e| {
            row.stock(e.reason.as_str(), i64::from(e.change), &e.note, &e.by, e.at_ms);
        })
        .on::<Committed, _>(|row, e| {
            row.stock("Sold", -i64::from(e.qty), &e.order_id, "checkout", e.at_ms);
        })
        .behaviors(|scenario| {
            vec![
                scenario("listed, priced twice, received, damaged and sold")
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(Listed {
                            name: "Kibble".into(),
                            price_cents: 6_499,
                            by: "Sam Rivera".into(),
                            at_ms: 1,
                            ..Listed::default()
                        }),
                    )
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(Restocked {
                            reference: "PO-1".into(),
                            qty: 10,
                            by: "Riley Chen".into(),
                            at_ms: 2,
                        }),
                    )
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(PriceChanged {
                            price_cents: 5_999,
                            previous_cents: 6_499,
                            by: "Sam Rivera".into(),
                            at_ms: 3,
                        }),
                    )
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(StockAdjusted {
                            reason: AdjustReason::Damage,
                            change: -1,
                            on_hand_after: 9,
                            note: "torn".into(),
                            by: "Riley Chen".into(),
                            at_ms: 4,
                        }),
                    )
                    .given::<crate::product::Product>(
                        "DOG-1",
                        ProductEvent::from(Committed {
                            cart_id: "cart_1".into(),
                            order_id: "ord_1".into(),
                            qty: 2,
                            unit_cents: 5_999,
                            at_ms: 5,
                        }),
                    )
                    .then_row(
                        "DOG-1",
                        ProductHistory {
                            on_hand: 7,
                            stock: vec![
                                StockEntry {
                                    kind: "Received".into(),
                                    change: 10,
                                    on_hand_after: 10,
                                    reference: "PO-1".into(),
                                    by: "Riley Chen".into(),
                                    at_ms: 2,
                                },
                                StockEntry {
                                    kind: "Damage".into(),
                                    change: -1,
                                    on_hand_after: 9,
                                    reference: "torn".into(),
                                    by: "Riley Chen".into(),
                                    at_ms: 4,
                                },
                                StockEntry {
                                    kind: "Sold".into(),
                                    change: -2,
                                    on_hand_after: 7,
                                    reference: "ord_1".into(),
                                    by: "checkout".into(),
                                    at_ms: 5,
                                },
                            ],
                            prices: vec![
                                PriceEntry {
                                    price_cents: 6_499,
                                    previous_cents: None,
                                    by: "Sam Rivera".into(),
                                    at_ms: 1,
                                },
                                PriceEntry {
                                    price_cents: 5_999,
                                    previous_cents: Some(6_499),
                                    by: "Sam Rivera".into(),
                                    at_ms: 3,
                                },
                            ],
                        },
                    ),
            ]
        })
}

triad_core::bind_projection!(ProductHistory, "ProductHistoryView", 1);
