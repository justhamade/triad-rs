//! Mock read models. Every value is copied from the `.dc.html` design files.
//!
//! Each function is named after the projection that will replace it in the next stage
//! (see `PORT_PLAN.md`). The design marks all figures as sample values; none of these
//! numbers are measurements.

/// SVG path data used for product and category art (24×24 viewBox, stroked).
pub mod icon {
    /// A bone.
    pub const BONE: &str = "M17 10c.7-.7 1.69 0 2.5 0a2.5 2.5 0 1 0 0-5 .5.5 0 0 1-.5-.5 2.5 2.5 0 1 0-5 0c0 .81.7 1.8 0 2.5l-7 7c-.7.7-1.69 0-2.5 0a2.5 2.5 0 0 0 0 5c.28 0 .5.22.5.5a2.5 2.5 0 1 0 5 0c0-.81-.7-1.8 0-2.5z";
    /// A ball of yarn.
    pub const YARN: &str = "M12 4a8 8 0 1 0 0 16a8 8 0 1 0 0-16zM6 8c4 0 9 3 11 9M5 14c4-1 8 0 10 4M9 4.5c1 4 5 8 10 9";
    /// A fish.
    pub const FISH: &str = "M3 12c3-5 9-6 13-3l5-3v12l-5-3c-4 3-10 2-13-3zM8 11h.01";
    /// A bird.
    pub const BIRD: &str = "M16 7h.01M3.4 18H12a8 8 0 0 0 8-8V7a4 4 0 0 0-7.3-2.3L2 20M20 7l2 .5-2 .5M10 18v3M14 17.7V21";
    /// A small pet.
    pub const SMALL: &str = "M12 8a6 6 0 1 0 0 12a6 6 0 1 0 0-12zM8 4a2 2 0 1 0 0 4a2 2 0 1 0 0-4zM16 4a2 2 0 1 0 0 4a2 2 0 1 0 0-4zM10 13h.01M14 13h.01";
    /// A pet bed.
    pub const BED: &str =
        "M3 18v-6a3 3 0 0 1 3-3h12a3 3 0 0 1 3 3v6M3 18h18M6 9V7a2 2 0 0 1 2-2h8a2 2 0 0 1 2 2v2";
    /// A food bag.
    pub const BAG: &str = "M6 7h12l1 13H5zM9 7a3 3 0 0 1 6 0";
    /// A water drop.
    pub const DROP: &str = "M12 3s6 6.5 6 11a6 6 0 0 1-12 0c0-4.5 6-11 6-11z";
}

/// Shared design colours for product tiles.
pub mod tint {
    /// Rust tile.
    pub const RUST: (&str, &str) = ("#FDE7DA", "#9A3412");
    /// Blue tile.
    pub const BLUE: (&str, &str) = ("#E3ECF7", "#1E4E8C");
    /// Green tile.
    pub const GREEN: (&str, &str) = ("#E6F2EA", "#23683F");
    /// Amber tile.
    pub const AMBER: (&str, &str) = ("#FBF0D9", "#8A5A00");
    /// Violet tile.
    pub const VIOLET: (&str, &str) = ("#F1E8F6", "#6B3D86");
}

/// Items already in the demo shopper's cart (`cart-7f3a`).
pub const CART_ITEMS: u32 = 2;

/// The SKU whose detail page the design shows.
pub const FEATURED_SKU: &str = "SKU-1042";

// ------------------------------------------------------------------------------ CatalogView

/// A row of `CatalogView`: one pet category and how many products it lists.
#[derive(Clone, Debug, PartialEq)]
pub struct Category {
    /// Display name.
    pub name: &'static str,
    /// Product count, formatted.
    pub count: &'static str,
    /// (background, ink) colours.
    pub tint: (&'static str, &'static str),
    /// Icon path.
    pub icon: &'static str,
}

/// `CatalogView`: the "Shop by pet" categories.
pub fn catalog_view() -> Vec<Category> {
    vec![
        Category {
            name: "Dogs",
            count: "1,480",
            tint: tint::RUST,
            icon: icon::BONE,
        },
        Category {
            name: "Cats",
            count: "1,120",
            tint: tint::BLUE,
            icon: icon::YARN,
        },
        Category {
            name: "Fish",
            count: "640",
            tint: tint::GREEN,
            icon: icon::FISH,
        },
        Category {
            name: "Birds",
            count: "410",
            tint: tint::AMBER,
            icon: icon::BIRD,
        },
        Category {
            name: "Small pets",
            count: "550",
            tint: tint::VIOLET,
            icon: icon::SMALL,
        },
    ]
}

// -------------------------------------------------------------------------- BestSellersView

/// Stock health shown as a coloured dot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StockLevel {
    /// Plenty available.
    Ok,
    /// Few left.
    Low,
    /// None available.
    Out,
}

impl StockLevel {
    /// The CSS class that colours the stock line.
    pub fn class(self) -> &'static str {
        match self {
            StockLevel::Ok => "stock-ok",
            StockLevel::Low => "stock-low",
            StockLevel::Out => "stock-out",
        }
    }
    /// Ink colour for the home page cards.
    pub fn ink(self) -> &'static str {
        match self {
            StockLevel::Ok => "#23683F",
            StockLevel::Low => "#8A5A00",
            StockLevel::Out => "#B42318",
        }
    }
    /// The level for a number of available units (the product page thresholds).
    pub fn for_available(available: i32) -> Self {
        if available > 5 {
            StockLevel::Ok
        } else if available > 0 {
            StockLevel::Low
        } else {
            StockLevel::Out
        }
    }
}

/// A row of `BestSellersView`.
#[derive(Clone, Debug, PartialEq)]
pub struct BestSeller {
    /// "Dogs · Food".
    pub category: &'static str,
    /// Product name.
    pub name: &'static str,
    /// Price, formatted.
    pub price: &'static str,
    /// Stock line from `InventoryLevels`.
    pub stock: &'static str,
    /// Stock colour.
    pub level: StockLevel,
    /// (background, ink) colours.
    pub tint: (&'static str, &'static str),
    /// Icon path.
    pub icon: &'static str,
}

/// `BestSellersView` joined with `InventoryLevels`: the home page's best sellers.
///
/// The design links every card to the one product page it has (`SKU-1042`), and names no SKU
/// for two of these products, so the mock carries none.
pub fn best_sellers_view() -> Vec<BestSeller> {
    vec![
        BestSeller {
            category: "Dogs · Food",
            name: "Trailhead Salmon Kibble, 12 kg",
            price: "$64.00",
            stock: "14 available · 8 reserved",
            level: StockLevel::Ok,
            tint: tint::RUST,
            icon: icon::BAG,
        },
        BestSeller {
            category: "Dogs · Beds",
            name: "Orthopedic Bolster Bed, Large",
            price: "$119.00",
            stock: "Only 3 left",
            level: StockLevel::Low,
            tint: tint::VIOLET,
            icon: icon::BED,
        },
        BestSeller {
            category: "Cats · Water",
            name: "Ceramic Water Fountain, 2 L",
            price: "$48.00",
            stock: "31 available",
            level: StockLevel::Ok,
            tint: tint::BLUE,
            icon: icon::DROP,
        },
        BestSeller {
            category: "Fish · Tanks",
            name: "Planted Aquarium Starter Kit, 60 L",
            price: "$189.00",
            stock: "9 available · 2 reserved",
            level: StockLevel::Ok,
            tint: tint::GREEN,
            icon: icon::FISH,
        },
    ]
}

/// One of the four "why" pillars on the home page.
#[derive(Clone, Debug, PartialEq)]
pub struct Pillar {
    /// Heading.
    pub title: &'static str,
    /// Mono metric line (sample values).
    pub metric: &'static str,
    /// Body copy.
    pub body: &'static str,
    /// Link text.
    pub cta: &'static str,
    /// Link target.
    pub href: &'static str,
}

/// The home page pillars.
pub fn pillars() -> Vec<Pillar> {
    vec![
        Pillar {
            title: "Nothing is overwritten",
            metric: "6 aggregates · 41 event types",
            body: "Carts, orders and stock levels are rebuilt from their events, so any order can be replayed to any version and support sees exactly what happened.",
            cta: "Replay an order",
            href: "/orders/10482",
        },
        Pillar {
            title: "Writes and reads split",
            metric: "query p99 0.9 ms · 9 read models",
            body: "Commands go to aggregates and append events. Pages read from projections shaped for that page, so browsing never touches the write side.",
            cta: "Watch a command land",
            href: "/product/SKU-1042",
        },
        Pillar {
            title: "Six bounded contexts",
            metric: "checkout saga across 4 contexts",
            body: "Catalog, Inventory, Ordering, Payments, Shipping and Customers each own their model and language, and talk through integration events instead of shared tables.",
            cta: "Play the checkout saga",
            href: "/checkout",
        },
        Pillar {
            title: "Fast by default",
            metric: "cold start 38 ms · 22 MB RSS",
            body: "One binary serves the API and the server-rendered pages. Typed commands and events are checked at compile time, from the aggregate to the HTML.",
            cta: "See live latency",
            href: "/inspector",
        },
    ]
}

// ------------------------------------------------------- ProductDetailView + InventoryLevels

/// A bag size option.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizeOption {
    /// "12 kg".
    pub label: &'static str,
    /// Price in dollars.
    pub price: f64,
}

/// A row of `ProductDetailView` joined with `InventoryLevels`.
#[derive(Clone, Debug, PartialEq)]
pub struct ProductDetail {
    /// SKU.
    pub sku: &'static str,
    /// "Trailhead · Dogs · Food".
    pub eyebrow: &'static str,
    /// Product name.
    pub name: &'static str,
    /// Short pitch.
    pub pitch: &'static str,
    /// Bag sizes.
    pub sizes: Vec<SizeOption>,
    /// Index of the size selected by default.
    pub default_size: usize,
    /// Photo placeholders: (background, ink, icon path).
    pub photos: Vec<(&'static str, &'static str, &'static str)>,
    /// Units on hand.
    pub on_hand: i32,
    /// Units reserved in carts.
    pub reserved: i32,
    /// Life stage spec.
    pub life_stage: &'static str,
}

/// `ProductDetailView` for one SKU. The mock only has the product the design shows.
pub fn product_detail_view(sku: &str) -> Option<ProductDetail> {
    (sku == FEATURED_SKU).then(|| ProductDetail {
        sku: FEATURED_SKU,
        eyebrow: "Trailhead · Dogs · Food",
        name: "Trailhead Salmon Kibble",
        pitch: "Grain-free adult dry food with wild-caught salmon as the first ingredient. Made in small batches.",
        sizes: vec![
            SizeOption { label: "3 kg", price: 22.0 },
            SizeOption { label: "6 kg", price: 38.0 },
            SizeOption { label: "12 kg", price: 64.0 },
        ],
        default_size: 2,
        photos: vec![
            (tint::RUST.0, tint::RUST.1, icon::BAG),
            (tint::AMBER.0, tint::AMBER.1, icon::BONE),
            (tint::GREEN.0, tint::GREEN.1, icon::FISH),
            (tint::BLUE.0, tint::BLUE.1, icon::DROP),
        ],
        on_hand: 22,
        reserved: 8,
        life_stage: "Adult",
    })
}

/// An event in an `inventory-SKU-…` stream, as the product page's inspector lists it.
#[derive(Clone, Debug, PartialEq)]
pub struct StockEvent {
    /// Stream version.
    pub version: u32,
    /// Event name.
    pub name: &'static str,
    /// Payload, shown as text.
    pub data: String,
    /// Units available after the event.
    pub available_after: i32,
    /// When.
    pub at: &'static str,
    /// Event colour.
    pub color: &'static str,
}

/// The six most recent events of `inventory-SKU-1042`, newest first.
pub fn inventory_stream_tail() -> Vec<StockEvent> {
    let e = |version, name, data: &str, available_after, at, color| StockEvent {
        version,
        name,
        data: data.to_string(),
        available_after,
        at,
        color,
    };
    vec![
        e(
            319,
            "StockReserved",
            "{ qty: 2, cart: \"cart-7f3a\" }",
            14,
            "Dec 4 17:05",
            "#FBBF24",
        ),
        e(
            318,
            "ReservationExpired",
            "{ qty: 3, cart: \"cart-4b2e\" }",
            16,
            "Dec 4 17:17",
            "#9AA3AF",
        ),
        e(
            317,
            "StockReserved",
            "{ qty: 3, cart: \"cart-4b2e\" }",
            13,
            "Dec 4 17:02",
            "#FBBF24",
        ),
        e(
            316,
            "StockReserved",
            "{ qty: 6, cart: \"cart-88aa\" }",
            16,
            "Dec 4 16:58",
            "#FBBF24",
        ),
        e(
            315,
            "StockCommitted",
            "{ qty: 2, order: \"order-10441\" }",
            22,
            "Dec 3 18:44",
            "#60A5FA",
        ),
        e(
            314,
            "StockReserved",
            "{ qty: 2, cart: \"cart-1c09\" }",
            22,
            "Dec 3 18:40",
            "#FBBF24",
        ),
    ]
}

// ------------------------------------------------------------------------------- Checkout

/// A line in the cart summary.
#[derive(Clone, Debug, PartialEq)]
pub struct CartLine {
    /// Product name.
    pub name: &'static str,
    /// "12 kg · Qty 1".
    pub detail: &'static str,
    /// Line total in dollars.
    pub total: f64,
    /// Thumbnail colour.
    pub tint: &'static str,
}

/// The demo cart, `cart-7f3a`.
pub fn cart_lines() -> Vec<CartLine> {
    vec![
        CartLine {
            name: "Trailhead Salmon Kibble",
            detail: "12 kg · Qty 1",
            total: 64.0,
            tint: tint::RUST.0,
        },
        CartLine {
            name: "Rope Tug Toy, Heavy-Duty",
            detail: "Qty 1",
            total: 14.5,
            tint: tint::AMBER.0,
        },
    ]
}

/// A delivery option.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DeliveryOption {
    /// Name.
    pub name: &'static str,
    /// When it arrives.
    pub eta: &'static str,
    /// Price in dollars (0 is free).
    pub price: f64,
}

/// Delivery options at checkout.
pub fn delivery_options() -> Vec<DeliveryOption> {
    vec![
        DeliveryOption {
            name: "Standard",
            eta: "Tue, Dec 8 · free over $75",
            price: 0.0,
        },
        DeliveryOption {
            name: "Express",
            eta: "Mon, Dec 7",
            price: 9.5,
        },
        DeliveryOption {
            name: "Pick up at YVR-1 warehouse",
            eta: "Ready in 2 hours",
            price: 0.0,
        },
    ]
}

/// GST rate applied at checkout.
pub const GST: f64 = 0.05;

/// One step of the CheckoutSaga.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SagaStep {
    /// Bounded context that handles the command.
    pub context: &'static str,
    /// Command the saga sends.
    pub command: &'static str,
    /// Event it waits for.
    pub event: &'static str,
    /// Step duration label (sample).
    pub ms: &'static str,
}

/// The CheckoutSaga steps.
pub fn saga_steps() -> Vec<SagaStep> {
    vec![
        SagaStep {
            context: "Ordering",
            command: "PlaceOrder",
            event: "OrderPlaced",
            ms: "1.9 ms",
        },
        SagaStep {
            context: "Inventory",
            command: "CommitStock",
            event: "StockCommitted",
            ms: "1.4 ms",
        },
        SagaStep {
            context: "Payments",
            command: "AuthorizePayment",
            event: "PaymentAuthorized",
            ms: "[PSP latency]",
        },
        SagaStep {
            context: "Ordering",
            command: "ConfirmOrder",
            event: "OrderConfirmed",
            ms: "1.1 ms",
        },
        SagaStep {
            context: "Shipping",
            command: "CreateShipment",
            event: "ShipmentRequested",
            ms: "1.6 ms",
        },
    ]
}

/// The compensation chain when the payment is declined.
pub const COMPENSATION: [&str; 4] = [
    "ReleaseStock",
    "StockReleased",
    "OrderCancelled",
    "CartRestored",
];

// ------------------------------------------------------------------------ OrderSummaryView

/// The fields of the Order aggregate that the replay panel shows.
pub const ORDER_FIELDS: [&str; 6] = ["status", "items", "total", "stock", "payment", "shipment"];

/// An event in `order-10482` and the fields it sets.
#[derive(Clone, Debug, PartialEq)]
pub struct OrderEvent {
    /// Event name.
    pub name: &'static str,
    /// Payload, shown as text.
    pub data: &'static str,
    /// Time.
    pub at: &'static str,
    /// Event colour.
    pub color: &'static str,
    /// Fields set by this event.
    pub sets: Vec<(&'static str, &'static str)>,
}

/// The seven events of `order-10482`.
pub fn order_stream() -> Vec<OrderEvent> {
    vec![
        OrderEvent {
            name: "OrderPlaced",
            data: "{ items: 2, total: 82.43, cart: \"cart-7f3a\" }",
            at: "17:06:02",
            color: "#4ADE80",
            sets: vec![
                ("status", "Placed"),
                ("items", "2"),
                ("total", "$82.43"),
                ("stock", "pending"),
                ("payment", "pending"),
            ],
        },
        OrderEvent {
            name: "StockCommitted",
            data: "{ skus: [\"SKU-1042\", \"SKU-0310\"] }",
            at: "17:06:02",
            color: "#FBBF24",
            sets: vec![("stock", "committed")],
        },
        OrderEvent {
            name: "PaymentAuthorized",
            data: "{ amount: 82.43, card: \"•••• 4242\" }",
            at: "17:06:03",
            color: "#4ADE80",
            sets: vec![("payment", "authorized $82.43")],
        },
        OrderEvent {
            name: "OrderConfirmed",
            data: "{ by: \"CheckoutSaga\" }",
            at: "17:06:03",
            color: "#60A5FA",
            sets: vec![("status", "Confirmed")],
        },
        OrderEvent {
            name: "ShipmentRequested",
            data: "{ warehouse: \"YVR-1\", service: \"standard\" }",
            at: "17:06:04",
            color: "#C4B5FD",
            sets: vec![("shipment", "requested · YVR-1")],
        },
        OrderEvent {
            name: "OrderPacked",
            data: "{ packer: \"station-4\", boxes: 1 }",
            at: "18:41:19",
            color: "#C4B5FD",
            sets: vec![("status", "Packed")],
        },
        OrderEvent {
            name: "ShipmentDispatched",
            data: "{ carrier: \"[CARRIER]\", tracking: \"[TRACKING #]\" }",
            at: "19:20:47",
            color: "#FB923C",
            sets: vec![
                ("status", "Shipped"),
                ("shipment", "in transit · [TRACKING #]"),
            ],
        },
    ]
}

/// Folds the first `upto + 1` events into the order's field values (`—` when unset).
/// This mirrors what `evolve` will do on the server in the next stage.
pub fn fold_order(events: &[OrderEvent], upto: usize) -> Vec<(&'static str, &'static str)> {
    ORDER_FIELDS
        .iter()
        .map(|&field| {
            let value = events
                .iter()
                .take(upto + 1)
                .flat_map(|e| e.sets.iter())
                .filter(|(k, _)| *k == field)
                .map(|(_, v)| *v)
                .next_back()
                .unwrap_or("—");
            (field, value)
        })
        .collect()
}

// ----------------------------------------------------------------- back office read models

/// A KPI tile in `KpiView`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kpi {
    /// Label.
    pub label: &'static str,
    /// Target value; the tile counts up to it.
    pub target: f64,
    /// How the value is written.
    pub format: KpiFormat,
    /// Delta badge.
    pub delta: &'static str,
    /// Badge tone class.
    pub tone: &'static str,
}

/// How a KPI value is formatted while it counts up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KpiFormat {
    /// `$412,880`.
    Dollars,
    /// `4,912`.
    Count,
    /// `$84.05`.
    Cents,
    /// `41.2%`.
    Percent,
    /// `$1.26M`.
    Millions,
}

impl Kpi {
    /// The value at count-up progress `p` in `[0, 1]`.
    pub fn at(&self, p: f64) -> String {
        let v = self.target * p;
        match self.format {
            KpiFormat::Dollars => format!("${}", crate::util::thousands(v.round() as u64)),
            KpiFormat::Count => crate::util::thousands(v.round() as u64),
            KpiFormat::Cents => format!("${v:.2}"),
            KpiFormat::Percent => format!("{v:.1}%"),
            KpiFormat::Millions => format!("${v:.2}M"),
        }
    }
}

/// `KpiView`: month-to-date figures.
pub fn kpi_view() -> Vec<Kpi> {
    vec![
        Kpi {
            label: "Net revenue",
            target: 412_880.0,
            format: KpiFormat::Dollars,
            delta: "+8.4% vs Nov",
            tone: "tone-ok",
        },
        Kpi {
            label: "Orders",
            target: 4912.0,
            format: KpiFormat::Count,
            delta: "+6.1% vs Nov",
            tone: "tone-ok",
        },
        Kpi {
            label: "Average order value",
            target: 84.05,
            format: KpiFormat::Cents,
            delta: "+2.2% vs Nov",
            tone: "tone-ok",
        },
        Kpi {
            label: "Gross margin",
            target: 41.2,
            format: KpiFormat::Percent,
            delta: "−0.6 pts vs Nov",
            tone: "tone-warn",
        },
        Kpi {
            label: "Active customers",
            target: 18_240.0,
            format: KpiFormat::Count,
            delta: "1,240 new",
            tone: "tone-neutral",
        },
        Kpi {
            label: "Inventory at cost",
            target: 1.26,
            format: KpiFormat::Millions,
            delta: "2 warehouses",
            tone: "tone-neutral",
        },
    ]
}

/// `RevenueByDay`: net revenue for the last 14 days, in thousands of dollars.
pub fn revenue_by_day() -> Vec<(&'static str, f64)> {
    vec![
        ("Nov 21", 11.8),
        ("Nov 22", 12.4),
        ("Nov 23", 13.1),
        ("Nov 24", 12.0),
        ("Nov 25", 14.6),
        ("Nov 26", 18.2),
        ("Nov 27", 17.5),
        ("Nov 28", 12.9),
        ("Nov 29", 13.4),
        ("Nov 30", 13.9),
        ("Dec 1", 12.7),
        ("Dec 2", 15.1),
        ("Dec 3", 19.6),
        ("Dec 4", 16.8),
    ]
}

/// A profit-and-loss line in `GeneralLedgerView`: (label, amount, is subtotal).
pub fn profit_and_loss() -> Vec<(&'static str, &'static str, bool)> {
    vec![
        ("Gross sales", "$431,200", false),
        ("Refunds", "($9,140)", false),
        ("Discounts", "($9,180)", false),
        ("Net revenue", "$412,880", true),
        ("Cost of goods sold", "($242,770)", false),
        ("Gross profit · 41.2%", "$170,110", true),
        ("Shipping costs", "($18,400)", false),
        ("Payment processing fees", "($12,390)", false),
        ("Contribution margin", "$139,320", true),
    ]
}

/// Cash and tax lines: (label, note, amount).
pub fn cash_and_tax() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("Pending payout", "· lands Mon, Dec 7", "$18,420.00"),
        ("GST collected", "· 5% of net revenue", "$20,644.00"),
        ("Refunds awaiting approval", "· 6 requests", "$412.30"),
        ("Supplier bills due", "· next 14 days", "$46,900.00"),
    ]
}

/// A journal entry in `GeneralLedgerView`: (source, debit, credit, amount).
pub fn journal_entries() -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    vec![
        (
            "Payment captured · #10482",
            "Cash clearing",
            "Sales revenue",
            "$78.50",
        ),
        (
            "Payment captured · #10482",
            "Cash clearing",
            "GST payable",
            "$3.93",
        ),
        (
            "Stock committed · #10482",
            "Cost of goods sold",
            "Inventory",
            "$44.10",
        ),
        (
            "Refund issued · #10455",
            "Sales returns",
            "Cash clearing",
            "$14.50",
        ),
    ]
}

/// A row of the live store activity feed.
#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    /// Unique id (for keyed lists).
    pub id: u64,
    /// "17:26:58".
    pub at: String,
    /// Human label.
    pub label: &'static str,
    /// Reference text.
    pub detail: String,
    /// Area (context) label.
    pub area: &'static str,
    /// Event name.
    pub event: &'static str,
    /// Stream id.
    pub stream: String,
    /// Event colour on the dark drawer.
    pub color: &'static str,
    /// Dot colour on the light table.
    pub dot: &'static str,
}

/// The activity feed as the admin page first renders it.
pub fn activity_seed() -> Vec<Activity> {
    let a = |id, at: &str, label, detail: &str, area, event, stream: &str, color, dot| Activity {
        id,
        at: at.into(),
        label,
        detail: detail.into(),
        area,
        event,
        stream: stream.into(),
        color,
        dot,
    };
    vec![
        a(
            6,
            "17:26:58",
            "Stock reserved",
            "SKU-1042 · 2 units",
            "Inventory",
            "StockReserved",
            "inventory-SKU-1042",
            "#FBBF24",
            "#B54708",
        ),
        a(
            5,
            "17:26:57",
            "Order placed",
            "Order #10482 · $82.43",
            "Orders",
            "OrderPlaced",
            "order-10482",
            "#4ADE80",
            "#067647",
        ),
        a(
            4,
            "17:26:55",
            "Item added to cart",
            "Cart 7f3a · Trailhead Salmon Kibble",
            "Orders",
            "ItemAddedToCart",
            "cart-7f3a",
            "#60A5FA",
            "#175CD3",
        ),
        a(
            3,
            "17:26:52",
            "Payment captured",
            "$84.10 · card •••• 1881",
            "Payments",
            "PaymentCaptured",
            "payment-88c1",
            "#4ADE80",
            "#067647",
        ),
        a(
            2,
            "17:26:49",
            "Shipment dispatched",
            "Shipment 5521 · YVR-1",
            "Shipping",
            "ShipmentDispatched",
            "shipment-5521",
            "#FB923C",
            "#175CD3",
        ),
        a(
            1,
            "17:26:44",
            "Price changed",
            "SKU-2210 · $12.25 → $11.75",
            "Catalog",
            "PriceChanged",
            "product-SKU-2210",
            "#C4B5FD",
            "#667085",
        ),
    ]
}

/// A row in the reorder queue (`InventoryLevels` below reorder point).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReorderItem {
    /// SKU.
    pub sku: &'static str,
    /// Name.
    pub name: &'static str,
    /// Warehouse.
    pub warehouse: &'static str,
    /// Units available.
    pub available: u32,
    /// Reorder point.
    pub point: u32,
    /// Supplier.
    pub supplier: &'static str,
    /// PO number the draft gets.
    pub po: &'static str,
}

/// `erp::ReorderQueue`.
pub fn reorder_queue() -> Vec<ReorderItem> {
    vec![
        ReorderItem {
            sku: "SKU-0661",
            name: "Orthopedic Bolster Bed, Large",
            warehouse: "YVR-1",
            available: 3,
            point: 10,
            supplier: "Northwood Pet Supply",
            po: "PO-2306",
        },
        ReorderItem {
            sku: "SKU-1877",
            name: "Feather Wand Teaser",
            warehouse: "YVR-1",
            available: 6,
            point: 25,
            supplier: "Kestrel Toys",
            po: "PO-2307",
        },
        ReorderItem {
            sku: "SKU-3120",
            name: "Timothy Hay Bundle, 1.5 kg",
            warehouse: "YYC-1",
            available: 12,
            point: 40,
            supplier: "Prairie Forage Co.",
            po: "PO-2308",
        },
        ReorderItem {
            sku: "SKU-2210",
            name: "Seed and Millet Blend, 2 kg",
            warehouse: "YVR-1",
            available: 18,
            point: 30,
            supplier: "Prairie Forage Co.",
            po: "PO-2309",
        },
    ]
}

/// `PurchaseOrderView`: (id, who, amount, status, tone class).
pub fn purchase_order_view() -> Vec<(
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
)> {
    vec![
        (
            "PO-2291",
            "Trailhead Foods · 24 × SKU-1042",
            "$936.00",
            "Received",
            "tone-ok",
        ),
        (
            "PO-2302",
            "Northwood Pet Supply · 3 lines",
            "$4,180.00",
            "In transit",
            "tone-info",
        ),
        (
            "PO-2304",
            "Aqua Habitat Ltd. · 2 lines",
            "$7,420.00",
            "Approved",
            "tone-warn",
        ),
        (
            "PO-2305",
            "Kestrel Toys · 5 lines",
            "$1,265.00",
            "Draft",
            "tone-neutral",
        ),
    ]
}

/// Customer segments: (label, value, note).
pub fn segments() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("New · last 30 days", "1,240", "First order this month"),
        ("Repeat", "6,880", "2+ orders in 12 months"),
        ("VIP", "412", "Over $1,000 lifetime"),
        ("At risk", "2,105", "No order in 90 days"),
    ]
}

/// A row of `Customer360View`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Customer {
    /// Initials.
    pub initials: &'static str,
    /// Name.
    pub name: &'static str,
    /// Pets.
    pub pets: &'static str,
    /// Segment.
    pub segment: &'static str,
    /// Lifetime value.
    pub ltv: &'static str,
    /// Last order.
    pub last: &'static str,
}

impl Customer {
    /// Badge tone class for the segment.
    pub fn tone(&self) -> &'static str {
        match self.segment {
            "VIP" => "tone-info",
            "New" => "tone-ok",
            "At risk" => "tone-warn",
            _ => "tone-neutral",
        }
    }
}

/// `Customer360View`.
pub fn customer_360_view() -> Vec<Customer> {
    vec![
        Customer {
            initials: "SR",
            name: "Sam Rivera",
            pets: "2 dogs",
            segment: "VIP",
            ltv: "$1,284.10",
            last: "Today",
        },
        Customer {
            initials: "PK",
            name: "Priya Kaur",
            pets: "1 cat, 1 rabbit",
            segment: "Repeat",
            ltv: "$642.75",
            last: "Dec 2",
        },
        Customer {
            initials: "ML",
            name: "Marcus Lee",
            pets: "Aquarium",
            segment: "Repeat",
            ltv: "$918.40",
            last: "Nov 29",
        },
        Customer {
            initials: "AO",
            name: "Ana Ortiz",
            pets: "1 parrot",
            segment: "New",
            ltv: "$56.20",
            last: "Dec 3",
        },
        Customer {
            initials: "JB",
            name: "Jordan Blake",
            pets: "3 cats",
            segment: "At risk",
            ltv: "$1,102.00",
            last: "Aug 30",
        },
    ]
}

/// `TicketQueueView`: (subject, age, who, linked order).
pub fn ticket_queue_view() -> Vec<(&'static str, &'static str, &'static str, &'static str)> {
    vec![
        (
            "Where is my order?",
            "12 min",
            "Jordan Blake",
            "Order #10471",
        ),
        (
            "Wrong bag size delivered",
            "1 h",
            "Priya Kaur",
            "Order #10455",
        ),
        (
            "Change delivery address",
            "3 h",
            "Ana Ortiz",
            "Order #10479",
        ),
    ]
}

/// `FunnelView`: (step, count, percent).
pub fn funnel_view() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("Sessions", "48,200", "100%"),
        ("Viewed a product", "21,900", "45.4%"),
        ("Added to cart", "6,120", "12.7%"),
        ("Started checkout", "3,410", "7.1%"),
        ("Ordered", "2,870", "5.95%"),
    ]
}

/// Top products month to date: (name, units, revenue).
pub fn top_products() -> Vec<(&'static str, &'static str, &'static str)> {
    vec![
        ("Trailhead Salmon Kibble, 12 kg", "612", "$39,168"),
        ("Planted Aquarium Starter Kit", "96", "$18,144"),
        ("Orthopedic Bolster Bed, Large", "141", "$16,779"),
        ("Ceramic Water Fountain, 2 L", "288", "$13,824"),
        ("Rope Tug Toy, Heavy-Duty", "540", "$7,830"),
    ]
}

// ------------------------------------------------------------------- triad-rs Inspector page

/// A bounded context card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoundedContext {
    /// Name.
    pub name: &'static str,
    /// Colour used for its events.
    pub color: &'static str,
    /// Events per minute (sample).
    pub rate: &'static str,
    /// Description.
    pub desc: &'static str,
    /// Aggregates it owns.
    pub aggregates: &'static str,
}

/// The six bounded contexts.
pub fn bounded_contexts() -> Vec<BoundedContext> {
    vec![
        BoundedContext {
            name: "Catalog",
            color: "#C4B5FD",
            rate: "42",
            desc: "Products, prices and copy. Publishes PriceChanged and ProductListed.",
            aggregates: "Product · Category",
        },
        BoundedContext {
            name: "Inventory",
            color: "#FBBF24",
            rate: "1,310",
            desc: "Stock on hand and reservations per SKU and warehouse.",
            aggregates: "StockItem",
        },
        BoundedContext {
            name: "Ordering",
            color: "#4ADE80",
            rate: "880",
            desc: "Carts and orders, plus the checkout saga that coordinates the rest.",
            aggregates: "Cart · Order · CheckoutSaga",
        },
        BoundedContext {
            name: "Payments",
            color: "#60A5FA",
            rate: "214",
            desc: "Authorizations, captures and refunds behind a payment-provider port.",
            aggregates: "Payment",
        },
        BoundedContext {
            name: "Shipping",
            color: "#FB923C",
            rate: "190",
            desc: "Shipments, packing and carrier handoff from each warehouse.",
            aggregates: "Shipment",
        },
        BoundedContext {
            name: "Customers",
            color: "#F9A8D4",
            rate: "65",
            desc: "Accounts, addresses and pet profiles used for recommendations.",
            aggregates: "Customer · Pet",
        },
    ]
}

/// The colour of a context's events.
pub fn context_color(name: &str) -> &'static str {
    bounded_contexts()
        .into_iter()
        .find(|c| c.name == name)
        .map_or("#9AA3AF", |c| c.color)
}

/// A row in the global event log.
#[derive(Clone, Debug, PartialEq)]
pub struct LogRow {
    /// Global log position.
    pub position: u64,
    /// Bounded context.
    pub context: &'static str,
    /// Stream id.
    pub stream: String,
    /// Event name.
    pub event: &'static str,
    /// The command or event that caused it.
    pub cause: &'static str,
    /// Append time, formatted.
    pub append: String,
}

/// The event log as the inspector first renders it, newest first.
pub fn event_log_seed() -> Vec<LogRow> {
    let r = |position, context, stream: &str, event, cause, append: &str| LogRow {
        position,
        context,
        stream: stream.into(),
        event,
        cause,
        append: append.into(),
    };
    vec![
        r(
            1_284_559,
            "Inventory",
            "inventory-SKU-1042",
            "StockReserved",
            "ItemAddedToCart",
            "0.31 ms",
        ),
        r(
            1_284_558,
            "Ordering",
            "cart-7f3a",
            "ItemAddedToCart",
            "AddItemToCart",
            "0.28 ms",
        ),
        r(
            1_284_557,
            "Shipping",
            "shipment-5521",
            "ShipmentDispatched",
            "DispatchShipment",
            "0.34 ms",
        ),
        r(
            1_284_556,
            "Payments",
            "payment-88c1",
            "PaymentAuthorized",
            "AuthorizePayment",
            "0.29 ms",
        ),
        r(
            1_284_555,
            "Inventory",
            "inventory-SKU-0310",
            "StockCommitted",
            "OrderPlaced",
            "0.27 ms",
        ),
        r(
            1_284_554,
            "Ordering",
            "order-10483",
            "OrderPlaced",
            "PlaceOrder",
            "0.33 ms",
        ),
        r(
            1_284_553,
            "Catalog",
            "product-SKU-2210",
            "PriceChanged",
            "ChangePrice",
            "0.26 ms",
        ),
        r(
            1_284_552,
            "Customers",
            "customer-4410",
            "PetProfileAdded",
            "AddPet",
            "0.30 ms",
        ),
        r(
            1_284_551,
            "Ordering",
            "cart-c2d9",
            "CartAbandoned",
            "timeout · 30 min",
            "0.25 ms",
        ),
        r(
            1_284_550,
            "Inventory",
            "inventory-SKU-0877",
            "ReservationExpired",
            "CartAbandoned",
            "0.29 ms",
        ),
    ]
}

/// A read model row on the inspector page: (name, serves, events behind).
pub fn read_models() -> Vec<(&'static str, &'static str, u32)> {
    vec![
        ("CatalogView", "Home, category pages, search", 0),
        ("ProductDetailView", "Product page", 0),
        ("InventoryLevels", "Stock badges, product page", 0),
        ("BestSellersView", "Home best sellers", 3),
        ("OrderSummaryView", "Order page, account history", 0),
        ("RevenueByDay", "Back office reports", 12),
    ]
}

/// A latency percentile row: (percentile, bar width, value).
pub type Percentile = (&'static str, &'static str, &'static str);

/// Latency over the last five minutes: (side, count, colour, percentiles).
pub fn latency() -> Vec<(&'static str, &'static str, &'static str, Vec<Percentile>)> {
    vec![
        (
            "Commands (write side)",
            "582,000 handled",
            "#FB923C",
            vec![
                ("p50", "28%", "0.6 ms"),
                ("p95", "62%", "1.4 ms"),
                ("p99", "92%", "2.1 ms"),
            ],
        ),
        (
            "Queries (read side)",
            "4.1M served",
            "#60A5FA",
            vec![
                ("p50", "10%", "0.2 ms"),
                ("p95", "22%", "0.5 ms"),
                ("p99", "40%", "0.9 ms"),
            ],
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_order_matches_the_design_states() {
        let events = order_stream();
        let at = |v: usize| fold_order(&events, v);
        assert_eq!(at(0)[0], ("status", "Placed"));
        assert_eq!(at(0)[5], ("shipment", "—"));
        assert_eq!(at(1)[3], ("stock", "committed"));
        assert_eq!(at(6)[0], ("status", "Shipped"));
        assert_eq!(at(6)[5], ("shipment", "in transit · [TRACKING #]"));
        assert_eq!(at(6)[4], ("payment", "authorized $82.43"));
    }

    #[test]
    fn kpis_count_up_to_the_design_values() {
        let k = kpi_view();
        assert_eq!(k[0].at(1.0), "$412,880");
        assert_eq!(k[1].at(1.0), "4,912");
        assert_eq!(k[2].at(1.0), "$84.05");
        assert_eq!(k[3].at(1.0), "41.2%");
        assert_eq!(k[5].at(1.0), "$1.26M");
        assert_eq!(k[0].at(0.0), "$0");
    }

    #[test]
    fn stock_levels_use_the_product_page_thresholds() {
        assert_eq!(StockLevel::for_available(14), StockLevel::Ok);
        assert_eq!(StockLevel::for_available(5), StockLevel::Low);
        assert_eq!(StockLevel::for_available(0), StockLevel::Out);
    }

    #[test]
    fn only_the_featured_product_has_a_detail_view() {
        assert!(product_detail_view(FEATURED_SKU).is_some());
        assert!(product_detail_view("SKU-0661").is_none());
    }
}
