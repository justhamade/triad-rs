//! Dashboard queries: sales by category, the overview and the funnel.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde_json::json;
use triad_core::QueryDecl;
use triad_core::prelude::*;

use crate::order::{OrderEvent, OrderStatus, placed_from, sample_place};
use crate::shared::{Category, DAY_MS, day_of};
use crate::views::{CatalogRow, FunnelRow, OrderRow};

use super::{number, office, refused, require_office, sold, three_products};

/// Revenue and units for one category.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CategorySales {
    /// Category.
    pub category: Category,
    /// Revenue, in cents.
    pub revenue_cents: u64,
    /// Units sold.
    pub units: u32,
}

/// Revenue by category, every category, largest first.
pub fn sales_by_category() -> QueryDecl {
    QueryDecl::new("SalesByCategory")
        .authorize(Arc::new(require_office))
        .route("/q/sales-by-category")
        .doc("Revenue and units sold per category, largest first; every category appears.")
        .select(|rows: &BTreeMap<String, CatalogRow>, _| {
            let mut out: Vec<_> = Category::ALL
                .iter()
                .map(|&category| {
                    let mine = rows
                        .values()
                        .filter(|r| r.category == category && !r.name.is_empty());
                    let (revenue_cents, units) =
                        mine.fold((0, 0), |(c, u), r| (c + r.revenue_cents, u + r.sold));
                    CategorySales {
                        category,
                        revenue_cents,
                        units,
                    }
                })
                .collect();
            out.sort_by_key(|c| std::cmp::Reverse(c.revenue_cents));
            Ok(out)
        })
        .scenario(
            three_products(office("cat first, then the rest"))
                .given("Product", "CAT-1", sold(2, 1_299))
                .given("Product", "DOG-2", sold(1, 899))
                .params(json!({}))
                .expect(vec![
                    CategorySales {
                        category: Category::Cat,
                        revenue_cents: 2_598,
                        units: 2,
                    },
                    CategorySales {
                        category: Category::Dog,
                        revenue_cents: 899,
                        units: 1,
                    },
                    CategorySales {
                        category: Category::Fish,
                        revenue_cents: 0,
                        units: 0,
                    },
                    CategorySales {
                        category: Category::Bird,
                        revenue_cents: 0,
                        units: 0,
                    },
                    CategorySales {
                        category: Category::SmallPets,
                        revenue_cents: 0,
                        units: 0,
                    },
                ]),
        )
        .scenario(refused("a stranger cannot read sales by category"))
}

/// One day on the dashboard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DayTotal {
    /// `YYYY-MM-DD`.
    pub day: String,
    /// Revenue from orders paid that day, in cents.
    pub revenue_cents: u64,
    /// Orders placed that day.
    pub orders: u32,
}

/// Orders in one status.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StatusCount {
    /// Status.
    pub status: OrderStatus,
    /// Orders in it, across all time.
    pub count: u32,
}

/// Headline numbers for a period and the one before it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Dashboard {
    /// Days in the period.
    pub days: u32,
    /// Revenue from orders paid in the period, in cents.
    pub revenue_cents: u64,
    /// The same, for the period before.
    pub prev_revenue_cents: u64,
    /// Orders placed in the period.
    pub orders: u32,
    /// The same, for the period before.
    pub prev_orders: u32,
    /// Paid orders in the period.
    pub paid: u32,
    /// The same, for the period before.
    pub prev_paid: u32,
    /// One entry per day of the period, oldest first.
    pub daily: Vec<DayTotal>,
    /// Orders per status, across all time, in lifecycle order.
    pub by_status: Vec<StatusCount>,
}

impl Dashboard {
    /// Average paid order in the period, in cents.
    #[must_use]
    pub fn average_cents(&self) -> u64 {
        self.revenue_cents
            .checked_div(u64::from(self.paid))
            .unwrap_or(0)
    }

    /// Average paid order in the period before, in cents.
    #[must_use]
    pub fn prev_average_cents(&self) -> u64 {
        self.prev_revenue_cents
            .checked_div(u64::from(self.prev_paid))
            .unwrap_or(0)
    }
}

/// Lifecycle order, for status counts.
pub const STATUSES: [OrderStatus; 5] = [
    OrderStatus::Placed,
    OrderStatus::Paid,
    OrderStatus::Shipped,
    OrderStatus::Delivered,
    OrderStatus::Cancelled,
];

/// Revenue and orders for the `days` (30) days up to `now_ms` (the latest order), with the
/// period before for comparison.
pub fn dashboard() -> QueryDecl {
    // region: tour-dashboard-query
    QueryDecl::new("Dashboard")
        .authorize(Arc::new(require_office))
        .route("/q/dashboard")
        .doc("Revenue, orders and paid orders for the `days` days (30 by default) ending on the day of `now_ms` (by default the latest order), the period before for comparison, a daily series and status counts.")
        .optional_param("now_ms")
        .optional_param("days")
        .live()
    // endregion
        .select(|rows: &BTreeMap<String, OrderRow>, params| {
            let days = number(params, "days").filter(|d| (1..=365).contains(d)).unwrap_or(30);
            let latest = rows.values().map(|r| r.placed_at).max().unwrap_or(0);
            let now = number(params, "now_ms").unwrap_or(latest);
            // Periods are whole days: today counts as the last day of the period.
            let end = (now.div_euclid(DAY_MS) + 1) * DAY_MS;
            let start = end - days * DAY_MS;
            let prev = start - days * DAY_MS;
            let mut daily: Vec<DayTotal> = (0..days)
                .map(|i| DayTotal { day: day_of(start + i * DAY_MS), revenue_cents: 0, orders: 0 })
                .collect();
            let mut out = Dashboard {
                days: u32::try_from(days).unwrap_or(30),
                revenue_cents: 0,
                prev_revenue_cents: 0,
                orders: 0,
                prev_orders: 0,
                paid: 0,
                prev_paid: 0,
                daily: Vec::new(),
                by_status: STATUSES.iter().map(|&status| StatusCount { status, count: 0 }).collect(),
            };
            let index = |ms: i64| usize::try_from((ms - start).div_euclid(DAY_MS)).ok();
            for r in rows.values().filter(|r| r.status != OrderStatus::New) {
                if let Some(s) = out.by_status.iter_mut().find(|s| s.status == r.status) {
                    s.count += 1;
                }
                if (start..end).contains(&r.placed_at) {
                    out.orders += 1;
                    if let Some(d) = index(r.placed_at).and_then(|i| daily.get_mut(i)) {
                        d.orders += 1;
                    }
                } else if (prev..start).contains(&r.placed_at) {
                    out.prev_orders += 1;
                }
                if let Some(paid_at) = r.paid_at {
                    if (start..end).contains(&paid_at) {
                        out.paid += 1;
                        out.revenue_cents += r.total_cents;
                        if let Some(d) = index(paid_at).and_then(|i| daily.get_mut(i)) {
                            d.revenue_cents += r.total_cents;
                        }
                    } else if (prev..start).contains(&paid_at) {
                        out.prev_paid += 1;
                        out.prev_revenue_cents += r.total_cents;
                    }
                }
            }
            out.daily = std::mem::take(&mut daily);
            Ok(out)
        })
        .scenario({
            // Day 3 (3 * DAY_MS + 10): one order placed and paid. Day 1: one placed, unpaid.
            let day3 = 3 * DAY_MS + 10;
            office("two days, against the two before")
                .given("Order", "ord_1", OrderEvent::from(placed_from(&sample_place(), DAY_MS + 5)))
                .given("Order", "ord_2", OrderEvent::from(placed_from(&sample_place(), day3)))
                .given("Order", "ord_2", OrderEvent::from(crate::order::sample_paid(vec![], 1, day3 + 1)))
                .params(json!({"now_ms": day3.to_string(), "days": "2"}))
                .expect(Dashboard {
                    days: 2,
                    revenue_cents: 6_499,
                    prev_revenue_cents: 0,
                    orders: 1,
                    prev_orders: 1,
                    paid: 1,
                    prev_paid: 0,
                    daily: vec![
                        DayTotal { day: "1970-01-03".into(), revenue_cents: 0, orders: 0 },
                        DayTotal { day: "1970-01-04".into(), revenue_cents: 6_499, orders: 1 },
                    ],
                    by_status: vec![
                        StatusCount { status: OrderStatus::Placed, count: 1 },
                        StatusCount { status: OrderStatus::Paid, count: 1 },
                        StatusCount { status: OrderStatus::Shipped, count: 0 },
                        StatusCount { status: OrderStatus::Delivered, count: 0 },
                        StatusCount { status: OrderStatus::Cancelled, count: 0 },
                    ],
                })
        })
        .scenario(refused("a stranger cannot read the dashboard"))
}

/// One step of the checkout funnel.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FunnelStep {
    /// What the step is.
    pub label: String,
    /// How many got this far.
    pub count: u32,
}

/// The checkout funnel, from "Added to cart" to "Shipped".
pub fn funnel() -> QueryDecl {
    QueryDecl::new("Funnel")
        .authorize(Arc::new(require_office))
        .route("/q/funnel")
        .doc("Carts with an item, checkouts, orders placed, paid and shipped, across all time.")
        .live()
        .select(|rows: &BTreeMap<String, FunnelRow>, _| {
            let sum = |f: fn(&FunnelRow) -> u32| rows.values().map(f).sum::<u32>();
            Ok(vec![
                FunnelStep {
                    label: "Added to cart".into(),
                    count: sum(|r| r.carts),
                },
                FunnelStep {
                    label: "Checked out".into(),
                    count: sum(|r| r.checkouts),
                },
                FunnelStep {
                    label: "Placed".into(),
                    count: sum(|r| r.placed),
                },
                FunnelStep {
                    label: "Paid".into(),
                    count: sum(|r| r.paid),
                },
                FunnelStep {
                    label: "Shipped".into(),
                    count: sum(|r| r.shipped),
                },
            ])
        })
        .scenario(
            office("two carts, one order paid")
                .given(
                    "Cart",
                    "cart_1",
                    crate::cart::CartEvent::from(crate::cart::ItemAdded {
                        sku: "DOG-1".into(),
                        qty: 1,
                    }),
                )
                .given(
                    "Cart",
                    "cart_2",
                    crate::cart::CartEvent::from(crate::cart::ItemAdded {
                        sku: "DOG-1".into(),
                        qty: 1,
                    }),
                )
                .given("Cart", "cart_1", crate::cart::sample_checked_out())
                .given(
                    "Order",
                    "ord_1",
                    OrderEvent::from(placed_from(&sample_place(), 1)),
                )
                .given(
                    "Order",
                    "ord_1",
                    OrderEvent::from(crate::order::sample_paid(vec![], 1, 2)),
                )
                .params(json!({}))
                .expect(vec![
                    FunnelStep {
                        label: "Added to cart".into(),
                        count: 2,
                    },
                    FunnelStep {
                        label: "Checked out".into(),
                        count: 1,
                    },
                    FunnelStep {
                        label: "Placed".into(),
                        count: 1,
                    },
                    FunnelStep {
                        label: "Paid".into(),
                        count: 1,
                    },
                    FunnelStep {
                        label: "Shipped".into(),
                        count: 0,
                    },
                ]),
        )
        .scenario(refused("a stranger cannot read the funnel"))
}
