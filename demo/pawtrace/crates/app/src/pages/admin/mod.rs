//! Store admin (`Admin.dc.html`): the corporate back office.
//!
//! The design switches tabs with buttons. Here each tab is a nested route under `/admin`, so
//! the nav uses real links with `aria-current="page"`. The shell owns the state that outlives a
//! tab change: the live activity feed, the notification bell, the toast and the drawer.

mod sections;

use leptos::prelude::*;
use leptos_router::components::Outlet;
use leptos_router::hooks::use_location;
use leptos_use_document_visibility::use_document_visibility;
use leptos_use_interval_fn::use_interval_fn;
use leptos_use_timeout_fn::use_timeout_fn;

use super::PageMeta;
use crate::components::icons::{Icon, PawLogo, SearchIcon, path};
use crate::components::inspector::{InspectorBar, InspectorDrawer};
use crate::mock::{self, Activity};
use crate::util::{Rng, flip_class};

pub use sections::{AdminAnalytics, AdminCustomers, AdminFinance, AdminInventory, AdminOverview};

/// How often the simulated store activity feed adds a row.
const FEED_MS: u64 = 2200;
/// How long a toast stays up.
const TOAST_MS: f64 = 4000.0;
/// Rows kept in the activity feed.
const FEED_ROWS: usize = 6;

/// One admin tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// `/admin`.
    Overview,
    /// `/admin/finance`.
    Finance,
    /// `/admin/inventory`.
    Inventory,
    /// `/admin/customers`.
    Customers,
    /// `/admin/analytics`.
    Analytics,
}

impl Tab {
    const ALL: [Tab; 5] = [
        Tab::Overview,
        Tab::Finance,
        Tab::Inventory,
        Tab::Customers,
        Tab::Analytics,
    ];

    fn from_path(path: &str) -> Self {
        match path.trim_end_matches('/').rsplit('/').next() {
            Some("finance") => Tab::Finance,
            Some("inventory") => Tab::Inventory,
            Some("customers") => Tab::Customers,
            Some("analytics") => Tab::Analytics,
            _ => Tab::Overview,
        }
    }
    fn href(self) -> &'static str {
        match self {
            Tab::Overview => "/admin",
            Tab::Finance => "/admin/finance",
            Tab::Inventory => "/admin/inventory",
            Tab::Customers => "/admin/customers",
            Tab::Analytics => "/admin/analytics",
        }
    }
    /// (nav group, nav label, badge)
    fn nav(self) -> (&'static str, &'static str, Option<&'static str>) {
        match self {
            Tab::Overview => ("Workspace", "Overview", None),
            Tab::Finance => ("Finance", "Ledger and P&L", None),
            Tab::Inventory => ("Operations", "Inventory and purchasing", Some("4")),
            Tab::Customers => ("Customers", "Accounts and support", Some("3")),
            Tab::Analytics => ("Insights", "Analytics", None),
        }
    }
    fn icon(self) -> &'static str {
        match self {
            Tab::Overview => "M3 3h7v9H3zM14 3h7v5h-7zM14 12h7v9h-7zM3 16h7v5H3z",
            Tab::Finance => "M12 2v20M17 5H9.5a3.5 3.5 0 0 0 0 7h5a3.5 3.5 0 0 1 0 7H6",
            Tab::Inventory => "M21 8l-9-5-9 5v8l9 5 9-5zM3 8l9 5 9-5M12 13v8",
            Tab::Customers => {
                "M16 21v-2a4 4 0 0 0-4-4H6a4 4 0 0 0-4 4v2M9 3a4 4 0 1 0 0 8a4 4 0 1 0 0-8zM22 21v-2a4 4 0 0 0-3-3.9M16 3.1a4 4 0 0 1 0 7.8"
            }
            Tab::Analytics => "M3 3v18h18M7 15l4-4 3 3 6-6",
        }
    }
    fn heading(self) -> &'static str {
        match self {
            Tab::Overview => "Overview",
            Tab::Finance => "Finance",
            Tab::Inventory => "Inventory and purchasing",
            Tab::Customers => "Customers",
            Tab::Analytics => "Analytics",
        }
    }
    fn action(self) -> &'static str {
        match self {
            Tab::Overview | Tab::Analytics => "Create report",
            Tab::Finance => "Close period",
            Tab::Inventory => "New purchase order",
            Tab::Customers => "New customer",
        }
    }
    /// (query, read models, timing)
    fn query(self) -> (&'static str, &'static [&'static str], &'static str) {
        match self {
            Tab::Overview => (
                "admin::Overview",
                &[
                    "KpiView",
                    "RevenueByDay",
                    "GeneralLedgerView",
                    "InventoryLevels",
                    "Customer360View",
                    "FunnelView",
                ],
                "1.8 ms",
            ),
            Tab::Finance => (
                "finance::ProfitAndLoss",
                &["GeneralLedgerView", "RevenueByDay", "PayoutSchedule"],
                "0.7 ms",
            ),
            Tab::Inventory => (
                "erp::ReorderQueue",
                &["InventoryLevels", "PurchaseOrderView"],
                "0.5 ms",
            ),
            Tab::Customers => (
                "crm::CustomerList",
                &["Customer360View", "TicketQueueView"],
                "0.6 ms",
            ),
            Tab::Analytics => (
                "analytics::Funnel",
                &["FunnelView", "BestSellersView"],
                "0.9 ms",
            ),
        }
    }
}

/// Shell state shared with the tab sections.
#[derive(Clone, Copy)]
pub struct AdminState {
    /// Live activity rows, newest first.
    pub feed: RwSignal<Vec<Activity>>,
    /// Whether the feed is updating.
    pub live: RwSignal<bool>,
    /// Alternates on every new row (restarts the slide-in animation).
    pub flip: RwSignal<bool>,
    /// Rows added since load.
    pub ticks: RwSignal<u64>,
    /// Shoppers online.
    pub online: RwSignal<i64>,
    /// Open carts.
    pub carts: RwSignal<i64>,
    /// The toast: (title, body).
    pub toast: RwSignal<Option<(String, String)>>,
    /// Restarts the toast's auto-dismiss timer.
    pub show_toast: Callback<(String, String)>,
}

/// The `/admin` layout: header, side nav, title bar, the tab (`<Outlet/>`), toast and drawer.
#[component]
pub fn AdminShell() -> impl IntoView {
    let location = use_location();
    let tab = Memo::new(move |_| Tab::from_path(&location.pathname.get()));

    let feed = RwSignal::new(mock::activity_seed());
    let live = RwSignal::new(true);
    let flip = RwSignal::new(false);
    let ticks = RwSignal::new(0_u64);
    let online = RwSignal::new(312_i64);
    let carts = RwSignal::new(88_i64);
    let notif = RwSignal::new(3_u32);
    let bell_flip = RwSignal::new(false);
    let bell_rung = RwSignal::new(false);
    let toast = RwSignal::new(None::<(String, String)>);
    let insp = RwSignal::new(false);
    let rng = StoredValue::new(Rng::new(0x5EED_2026));

    let hide = use_timeout_fn(move |_: ()| toast.set(None), TOAST_MS);
    let show_toast = {
        let (start, stop) = (hide.start.clone(), hide.stop.clone());
        Callback::new(move |t: (String, String)| {
            stop();
            toast.set(Some(t));
            start(());
        })
    };
    let close_toast = {
        let stop = hide.stop.clone();
        move |_| {
            stop();
            toast.set(None);
        }
    };

    let visibility = use_document_visibility();
    use_interval_fn(
        move || {
            if !live.get_untracked()
                || visibility.get_untracked() == web_sys::VisibilityState::Hidden
            {
                return;
            }
            let n = ticks.get_untracked();
            let row = rng
                .try_update_value(|r| simulated_activity(r, n))
                .expect("rng is alive");
            let ordered = row.event == "OrderPlaced";
            if ordered {
                notif.update(|v| *v += 1);
                bell_flip.update(|f| *f = !*f);
                bell_rung.set(true);
            }
            feed.update(|f| {
                f.insert(0, row);
                f.truncate(FEED_ROWS);
            });
            flip.update(|f| *f = !*f);
            ticks.set(n + 1);
            let (d_online, d_carts) = rng
                .try_update_value(|r| (r.below(9) as i64 - 4, r.below(5) as i64 - 2))
                .expect("rng is alive");
            online.update(|o| *o = (*o + d_online).max(250));
            carts.update(|c| *c = (*c + d_carts).max(60));
        },
        FEED_MS,
    );

    provide_context(AdminState {
        feed,
        live,
        flip,
        ticks,
        online,
        carts,
        toast,
        show_toast,
    });

    view! {
        <PageMeta title="Pawtrace Admin Console".into() theme="theme-admin"/>
        <div class="a-page">
            <header class="a-header">
                <div class="a-header-in">
                    <a class="a-logo" href="/"><PawLogo size=22 stroke="#FFFFFF"/><span>"Pawtrace"</span></a>
                    <span aria-hidden="true" class="a-sep"></span>
                    <span style="font-size: 14px; color: #D0D5DD">"Admin console"</span>
                    <span class="a-demo">"Demo"</span>
                    <label class="a-search">
                        <SearchIcon size=16 stroke="#98A2B3"/>
                        <span class="sr-only">"Search admin"</span>
                        <input type="search" placeholder="Search orders, customers, SKUs"/>
                        <kbd>"/"</kbd>
                    </label>
                    <div style="display: flex; gap: 4px; align-items: center">
                        <button type="button" class="hdr-btn" aria-label="Help">
                            <svg aria-hidden="true" width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"></circle><path d=path::HELP></path></svg>
                        </button>
                        <button type="button" class="hdr-btn" aria-label=move || format!("Notifications, {} unread", notif.get())>
                            <span class=move || if bell_rung.get() { flip_class(bell_flip.get(), "swing-a", "swing-b") } else { "" }>
                                <Icon d=path::BELL width="1.8"/>
                            </span>
                            <span class=move || format!("bell-badge {}", if bell_rung.get() { flip_class(bell_flip.get(), "badge-a", "badge-b") } else { "" })>{notif}</span>
                        </button>
                        <span class="avatar" role="img" aria-label="Signed in as Store Admin">"SA"</span>
                    </div>
                </div>
            </header>

            <div class="a-body">
                <nav class="a-nav" aria-label="Admin sections">
                    {Tab::ALL.into_iter().map(|t| {
                        let (group, label, badge) = t.nav();
                        view! {
                            <div class="a-nav-group">
                                <span class="a-nav-label">{group}</span>
                                <a class="nav-i" href=t.href() aria-current=move || (tab.get() == t).then_some("page")>
                                    <Icon d=t.icon() size=16 width="1.8"/>
                                    <span style="flex: 1">{label}</span>
                                    {badge.map(|b| view! { <span class="nav-badge">{b}</span> })}
                                </a>
                            </div>
                        }
                    }).collect_view()}
                    <div class="a-nav-foot">
                        <a class="nav-i" href="/inspector">"System health"</a>
                        <a class="nav-i" href="/">"View storefront"</a>
                    </div>
                </nav>

                <main class="a-main">
                    <div class="a-titlebar">
                        <nav aria-label="Breadcrumb" class="a-crumb"><span>"Admin"</span><span aria-hidden="true">"/"</span><span>{move || tab.get().heading()}</span></nav>
                        <div class="a-title-row">
                            <div style="display: flex; flex-direction: column; gap: 4px">
                                // Re-rendered per tab, so the title animation replays on every switch.
                                {move || view! { <h1 class="a-title title-b">{tab.get().heading()}</h1> }}
                                <span class="a-sub">"December 2026 · month to date · all warehouses · figures in CAD"</span>
                            </div>
                            <div class="a-actions">
                                <label class="a-period">"Period"
                                    <select class="field">
                                        <option>"Month to date"</option>
                                        <option>"Last 7 days"</option>
                                        <option>"Quarter to date"</option>
                                        <option>"Year to date"</option>
                                    </select>
                                </label>
                                <a class="btn btn-secondary" href=move || tab.get().href()><Icon d=path::DOWNLOAD size=16 width="1.8"/>"Export"</a>
                                <a class="btn btn-primary" href=move || tab.get().href()>{move || tab.get().action()}</a>
                            </div>
                        </div>
                    </div>
                    <Outlet/>
                </main>
            </div>

            <Show when=move || toast.get().is_some()>
                <div class="toast" role="status">
                    <span style="width: 28px; height: 28px; border-radius: 14px; background: #ECFDF3; display: flex; align-items: center; justify-content: center; flex: none">
                        <Icon d=path::CHECK size=15 width="2.6" stroke="#067647"/>
                    </span>
                    <span style="flex: 1; display: flex; flex-direction: column; gap: 2px">
                        <span style="font-weight: 600; font-size: 14px; color: #101828">{move || toast.get().map(|t| t.0)}</span>
                        <span style="font-size: 13px; color: #475467">{move || toast.get().map(|t| t.1)}</span>
                    </span>
                    <button type="button" class="btn btn-small" on:click=close_toast.clone() aria-label="Dismiss" style="width: 28px; height: 28px; padding: 0; border: 0; background: transparent; color: #667085; display: flex; align-items: center; justify-content: center">
                        <Icon d=path::X size=14/>
                    </button>
                </div>
            </Show>

            <InspectorDrawer open=insp ms=Signal::derive(move || tab.get().query().2.to_string())>
                <InspectorBar slot>
                    <span class="insp-kind">"QUERY"</span>
                    <span class="insp-name">{move || tab.get().query().0}</span>
                </InspectorBar>
                <section aria-labelledby="ai-h" class="a-dcard" style="flex: 1 1 320px">
                    <h2 id="ai-h">"Read models behind this view"</h2>
                    <code style="font-size: 13px; color: #E6E8EB">{move || tab.get().query().0}</code>
                    {move || tab.get().query().1.iter().map(|m| view! {
                        <span class="mono" style="display: flex; justify-content: space-between; gap: 12px; font-size: 12px; padding: 6px 0; border-top: 1px solid #262C35">
                            <span>{*m}</span><span style="color: #4ADE80">"caught up"</span>
                        </span>
                    }).collect_view()}
                    <p style="margin: 0; font-size: 13px; line-height: 1.55; color: #9AA3AF">"Finance, inventory, customer and funnel figures are all projections of the same event log the storefront writes. Nothing here is a separate reporting database."</p>
                </section>
                <section aria-labelledby="ae-h" class="a-dcard" style="flex: 2 1 480px">
                    <div style="display: flex; justify-content: space-between; gap: 12px; align-items: baseline; flex-wrap: wrap">
                        <h2 id="ae-h">"Raw events feeding the activity table"</h2>
                        <a class="insp-full" href="/inspector">"Full inspector"</a>
                    </div>
                    <div class="mono" style="display: flex; flex-direction: column; font-size: 12px">
                        <For each=move || feed.get() key=|r| r.id let:r>
                            <div style="display: grid; grid-template-columns: 52px minmax(0, 1fr) auto; gap: 12px; padding: 7px 0; border-top: 1px solid #262C35">
                                <span style="color: #9AA3AF">{r.at.clone()}</span>
                                <span style="overflow: hidden; text-overflow: ellipsis; white-space: nowrap">
                                    <span style=format!("color: {}", r.color)>{r.event}</span>" "<span style="color: #9AA3AF">{r.stream.clone()}</span>
                                </span>
                                <span style="color: #9AA3AF">{r.area}</span>
                            </div>
                        </For>
                    </div>
                </section>
            </InspectorDrawer>
        </div>
    }
}

/// One simulated row for the live feed (the design's `setInterval` fake feed). The next stage
/// replaces this with an event-store subscription pushed over SSE.
fn simulated_activity(rng: &mut Rng, n: u64) -> Activity {
    let secs = 17 * 3600 + 27 * 60 + n * 2 + 2;
    let at = format!("{:02}:{:02}:{:02}", secs / 3600, secs / 60 % 60, secs % 60);
    let id = 1000 + n;
    let price = 40.0 + rng.next_f64() * 120.0;
    let mk = |label, detail: String, area, event, stream: String, color, dot| Activity {
        id,
        at: at.clone(),
        label,
        detail,
        area,
        event,
        stream,
        color,
        dot,
    };
    match rng.below(6) {
        0 => {
            let k = 1000 + rng.below(3000);
            mk(
                "Stock reserved",
                format!("SKU-{k} · {} units", 1 + rng.below(3)),
                "Inventory",
                "StockReserved",
                format!("inventory-SKU-{k}"),
                "#FBBF24",
                "#B54708",
            )
        }
        1 => mk(
            "Order placed",
            format!("Order #{} · ${price:.2}", 10484 + n),
            "Orders",
            "OrderPlaced",
            format!("order-{}", 10484 + n),
            "#4ADE80",
            "#067647",
        ),
        2 => {
            let c = rng.hex4();
            mk(
                "Item added to cart",
                format!("Cart {c}"),
                "Orders",
                "ItemAddedToCart",
                format!("cart-{c}"),
                "#60A5FA",
                "#175CD3",
            )
        }
        3 => mk(
            "Payment captured",
            format!("${price:.2}"),
            "Payments",
            "PaymentCaptured",
            format!("payment-{}", rng.hex4()),
            "#4ADE80",
            "#067647",
        ),
        4 => {
            let c = 5522 + n;
            mk(
                "Shipment dispatched",
                format!("Shipment {c} · YVR-1"),
                "Shipping",
                "ShipmentDispatched",
                format!("shipment-{c}"),
                "#FB923C",
                "#175CD3",
            )
        }
        _ => {
            let c = rng.hex4();
            mk(
                "New customer account",
                format!("Customer {c}"),
                "Customers",
                "CustomerRegistered",
                format!("customer-{c}"),
                "#F9A8D4",
                "#667085",
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabs_round_trip_through_their_paths() {
        for t in Tab::ALL {
            assert_eq!(Tab::from_path(t.href()), t);
        }
        assert_eq!(Tab::from_path("/admin/"), Tab::Overview);
    }

    #[test]
    fn simulated_rows_have_clock_times_after_the_seed() {
        let mut rng = Rng::new(3);
        assert_eq!(simulated_activity(&mut rng, 0).at, "17:27:02");
        assert_eq!(simulated_activity(&mut rng, 29).at, "17:28:00");
    }
}
