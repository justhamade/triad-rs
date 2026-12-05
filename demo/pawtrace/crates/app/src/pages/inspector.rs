//! The triad-rs Inspector (`Console.dc.html`): the event log, read models and latency.
//!
//! The log grows from a simulated feed at the design's 1.6 s cadence, and rebuilds advance in
//! 120 ms steps. The next stage reads the event store and projection checkpoints instead.

use std::collections::{HashMap, HashSet};

use leptos::prelude::*;
use leptos_use_document_visibility::use_document_visibility;
use leptos_use_interval_fn::use_interval_fn;

use super::PageMeta;
use crate::mock::{self, LogRow};
use crate::util::{Rng, flip_class, thousands};

/// How often the simulated log appends.
const TICK_MS: u64 = 1600;
/// How often a rebuild advances.
const REBUILD_MS: u64 = 120;
/// Rebuild progress per step.
const REBUILD_STEP: f64 = 0.04;
/// Rows kept in the log.
const LOG_ROWS: usize = 10;
/// The head position the page first renders.
const HEAD: u64 = 1_284_559;
/// Events stored today, as of `HEAD`.
const TODAY_AT_HEAD: u64 = 184_920;

/// The `/inspector` page.
#[component]
pub fn InspectorPage() -> impl IntoView {
    let filter = RwSignal::new(None::<&'static str>);
    let log = RwSignal::new(mock::event_log_seed());
    let ticked = RwSignal::new(false);
    let pos = RwSignal::new(HEAD);
    let count = RwSignal::new(HEAD);
    let live = RwSignal::new(true);
    let flip = RwSignal::new(false);
    let rebuilding = RwSignal::new(HashMap::<&'static str, f64>::new());
    let rebuilt = RwSignal::new(HashSet::<&'static str>::new());
    let rng = StoredValue::new(Rng::new(1_284_559));

    let visibility = use_document_visibility();
    use_interval_fn(
        move || {
            if !live.get_untracked()
                || visibility.get_untracked() == web_sys::VisibilityState::Hidden
            {
                return;
            }
            let (row, added) = rng
                .try_update_value(|r| {
                    let row = simulated_row(r, pos.get_untracked());
                    (row, 30 + r.below(25))
                })
                .expect("rng is alive");
            pos.set(row.position);
            log.update(|l| {
                l.insert(0, row);
                l.truncate(LOG_ROWS);
            });
            count.update(|c| *c += added);
            flip.update(|f| *f = !*f);
            ticked.set(true);
        },
        TICK_MS,
    );
    use_interval_fn(
        move || {
            if rebuilding.with_untracked(HashMap::is_empty) {
                return;
            }
            let mut done = Vec::new();
            rebuilding.update(|rb| {
                for (name, p) in rb.iter_mut() {
                    *p += REBUILD_STEP;
                    if *p >= 1.0 {
                        done.push(*name);
                    }
                }
                rb.retain(|_, p| *p < 1.0);
            });
            if !done.is_empty() {
                rebuilt.update(|f| f.extend(done));
            }
        },
        REBUILD_MS,
    );

    let newest = Memo::new(move |_| log.with(|l| l.first().map(|r| r.position)));
    let shown = move || {
        let f = filter.get();
        log.get()
            .into_iter()
            .filter(|r| f.is_none_or(|c| c == r.context))
            .collect::<Vec<_>>()
    };

    view! {
        <PageMeta title="triad-rs Inspector — Pawtrace".into() theme="theme-console"/>
        <div class="c-page">
            <header style="border-bottom: 1px solid #262C35">
                <div style="max-width: 1280px; margin: 0 auto; padding: 16px 24px; display: flex; flex-wrap: wrap; gap: 16px; align-items: center; justify-content: space-between">
                    <div style="display: flex; gap: 14px; align-items: center; flex-wrap: wrap">
                        <span class="mono" style="font-weight: 500; font-size: 18px; color: #FB923C">"triad-rs"</span>
                        <span class="display" style="font-weight: 600; font-size: 20px">"Inspector"</span>
                        <span class="mono" style="font-size: 12px; color: #9AA3AF; border: 1px solid #262C35; border-radius: 6px; padding: 5px 8px">"pawtrace · demo · v0.1.0"</span>
                    </div>
                    <div style="display: flex; gap: 16px; align-items: center; flex-wrap: wrap; font-size: 14px">
                        <button
                            type="button"
                            class="btn"
                            on:click=move |_| live.update(|l| *l = !*l)
                            aria-pressed=move || (!live.get()).to_string()
                            style="display: inline-flex; gap: 10px; align-items: center; height: 40px; padding: 0 14px; border-radius: 999px; font-size: 13px; font-weight: 500"
                        >
                            <span class="live-dot" class:on=live class:ping=live></span>
                            {move || if live.get() { "Live · pause stream" } else { "Paused · resume stream" }}
                        </button>
                        <a href="/" style="font-weight: 600; padding: 10px 0">"← Back to the store"</a>
                    </div>
                </div>
            </header>

            <main style="max-width: 1280px; margin: 0 auto; padding: 32px 24px 56px; display: flex; flex-direction: column; gap: 28px">
                <div class="rise" style="display: flex; flex-direction: column; gap: 10px; max-width: 780px">
                    <h1 class="display" style="margin: 0; font-weight: 700; font-size: 44px; letter-spacing: -0.025em; line-height: 1.05">"Everything the store did, as it happened"</h1>
                    <p style="margin: 0; font-size: 17px; line-height: 1.55; color: #9AA3AF">"One Rust binary, one append-only event store, six bounded contexts and nine read models. This screen reads the same streams the store writes."</p>
                </div>

                <section aria-label="Key numbers" style="display: grid; grid-template-columns: repeat(auto-fill, minmax(190px, 1fr)); gap: 12px">
                    <Kpi label="Commands / sec" value=Signal::stored("1,940".into()) sub=Signal::stored("peak 3,120 today".into()) ink="#9AA3AF"/>
                    <Kpi
                        label="Events stored"
                        value=Signal::derive(move || thousands(count.get()))
                        sub=Signal::derive(move || format!("+{} today", thousands(TODAY_AT_HEAD + count.get() - HEAD)))
                        ink="#4ADE80"
                    />
                    <Kpi label="Command p99" value=Signal::stored("2.1 ms".into()) sub=Signal::stored("load + decide + append".into()) ink="#9AA3AF"/>
                    <Kpi label="Query p99" value=Signal::stored("0.9 ms".into()) sub=Signal::stored("single read-model row".into()) ink="#9AA3AF"/>
                    <Kpi label="Projection lag" value=Signal::stored("14 ms".into()) sub=Signal::stored("worst: RevenueByDay".into()) ink="#FBBF24"/>
                    <Kpi label="Memory" value=Signal::stored("22 MB".into()) sub=Signal::stored("one process, RSS".into()) ink="#9AA3AF"/>
                </section>

                <section aria-labelledby="ctx-h" style="display: flex; flex-direction: column; gap: 14px">
                    <div style="display: flex; flex-wrap: wrap; gap: 12px; justify-content: space-between; align-items: baseline">
                        <h2 id="ctx-h" class="display" style="margin: 0; font-size: 24px; font-weight: 600">"Bounded contexts"</h2>
                        <span style="font-size: 14px; color: #9AA3AF">"Pick one to filter the event log"</span>
                    </div>
                    <div style="display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 12px">
                        {mock::bounded_contexts().into_iter().map(|c| {
                            let on = move || filter.get() == Some(c.name);
                            view! {
                                <button
                                    type="button"
                                    class="ctx"
                                    class:on=on
                                    aria-pressed=move || on().to_string()
                                    on:click=move |_| filter.update(|f| *f = if *f == Some(c.name) { None } else { Some(c.name) })
                                >
                                    <span style="display: flex; justify-content: space-between; gap: 12px; align-items: center; width: 100%">
                                        <span style="font-weight: 600; font-size: 17px; color: #E6E8EB">{c.name}</span>
                                        <span class="mono" style=format!("font-size: 12px; color: {}", c.color)>{c.rate}"/min"</span>
                                    </span>
                                    <span style="font-size: 14px; line-height: 1.5; color: #9AA3AF; text-align: left">{c.desc}</span>
                                    <span class="mono" style="font-size: 12px; color: #9AA3AF; text-align: left">{c.aggregates}</span>
                                </button>
                            }
                        }).collect_view()}
                    </div>
                </section>

                <section aria-labelledby="log-h" style="display: flex; flex-direction: column; gap: 14px">
                    <div style="display: flex; flex-wrap: wrap; gap: 12px; justify-content: space-between; align-items: center">
                        <h2 id="log-h" class="display" style="margin: 0; font-size: 24px; font-weight: 600">"Event log · "{move || filter.get().unwrap_or("all contexts")}</h2>
                        <button type="button" class="btn" on:click=move |_| filter.set(None) style="height: 44px; padding: 0 16px; border-radius: 10px; font-size: 14px; font-weight: 500">"Show all contexts"</button>
                    </div>
                    <div style="overflow-x: auto; border: 1px solid #262C35; border-radius: 14px">
                        <table class="mono tnum" style="width: 100%; min-width: 760px; border-collapse: collapse; font-size: 13px">
                            <thead>
                                <tr style="background: #161A20; color: #9AA3AF; text-align: left">
                                    <th scope="col" style="padding: 12px 16px; font-weight: 500">"Position"</th>
                                    <th scope="col" style="padding: 12px 16px; font-weight: 500">"Context"</th>
                                    <th scope="col" style="padding: 12px 16px; font-weight: 500">"Stream"</th>
                                    <th scope="col" style="padding: 12px 16px; font-weight: 500">"Event"</th>
                                    <th scope="col" style="padding: 12px 16px; font-weight: 500">"Caused by"</th>
                                    <th scope="col" style="padding: 12px 16px; font-weight: 500; text-align: right">"Append"</th>
                                </tr>
                            </thead>
                            <tbody>
                                <For each=shown key=|r| r.position let:r>
                                    <tr
                                        class=move || if ticked.get() && newest.get() == Some(r.position) { flip_class(flip.get(), "row-a", "row-b") } else { "" }
                                        style="border-top: 1px solid #262C35"
                                    >
                                        <td style="padding: 11px 16px; color: #9AA3AF">{thousands(r.position)}</td>
                                        <td style="padding: 11px 16px">{r.context}</td>
                                        <td style="padding: 11px 16px; color: #9AA3AF">{r.stream.clone()}</td>
                                        <td style=format!("padding: 11px 16px; color: {}", mock::context_color(r.context))>{r.event}</td>
                                        <td style="padding: 11px 16px; color: #9AA3AF">{r.cause}</td>
                                        <td style="padding: 11px 16px; text-align: right; color: #4ADE80">{r.append.clone()}</td>
                                    </tr>
                                </For>
                            </tbody>
                        </table>
                    </div>
                </section>

                <div style="display: flex; flex-wrap: wrap; gap: 20px; align-items: flex-start">
                    <section aria-labelledby="proj-h" style="flex: 3 1 520px; min-width: 0; background: #161A20; border: 1px solid #262C35; border-radius: 18px; padding: 22px; display: flex; flex-direction: column; gap: 14px">
                        <div style="display: flex; justify-content: space-between; gap: 12px; align-items: baseline; flex-wrap: wrap">
                            <h2 id="proj-h" class="display" style="margin: 0; font-size: 22px; font-weight: 600">"Read models"</h2>
                            <span class="mono" style="font-size: 12px; color: #9AA3AF">"head @ "{thousands(HEAD)}</span>
                        </div>
                        {mock::read_models().into_iter().map(|(name, serves, lag)| {
                            let state = Memo::new(move |_| ProjectionState::of(
                                rebuilding.with(|rb| rb.get(name).copied()),
                                rebuilt.with(|f| f.contains(name)),
                                lag,
                            ));
                            let toggle = move |_| match state.get_untracked() {
                                ProjectionState::Replaying(_) => rebuilding.update(|rb| { rb.remove(name); }),
                                _ => {
                                    rebuilding.update(|rb| { rb.insert(name, 0.0); });
                                    rebuilt.update(|f| { f.remove(name); });
                                }
                            };
                            view! {
                                <div style="display: flex; flex-wrap: wrap; gap: 12px; align-items: center; padding: 10px 0; border-top: 1px solid #262C35">
                                    <span style="flex: 1 1 180px; min-width: 0; display: flex; flex-direction: column; gap: 2px">
                                        <span class="mono" style="font-size: 14px">{name}</span>
                                        <span style="font-size: 12px; color: #9AA3AF">{serves}</span>
                                    </span>
                                    <span style="flex: 0 0 150px; display: flex; flex-direction: column; gap: 6px">
                                        <span class=move || format!("proj-status {}", state.get().tone())>{move || state.get().label()}</span>
                                        <span aria-hidden="true" style="display: block; height: 4px; border-radius: 2px; background: #262C35; overflow: hidden">
                                            <span class=move || format!("prog {}", state.get().tone()) style=move || format!("transform: scaleX({:.3})", state.get().progress())></span>
                                        </span>
                                    </span>
                                    <button type="button" class="btn" on:click=toggle style="height: 44px; padding: 0 14px; border-radius: 10px; background: #0E1013; font-size: 13px; font-weight: 500">
                                        {move || if matches!(state.get(), ProjectionState::Replaying(_)) { "Cancel" } else { "Rebuild" }}
                                    </button>
                                </div>
                            }
                        }).collect_view()}
                    </section>

                    <section aria-labelledby="lat-h" style="flex: 2 1 360px; min-width: 0; background: #161A20; border: 1px solid #262C35; border-radius: 18px; padding: 22px; display: flex; flex-direction: column; gap: 18px">
                        <h2 id="lat-h" class="display" style="margin: 0; font-size: 22px; font-weight: 600">"Latency, last 5 min"</h2>
                        {mock::latency().into_iter().enumerate().map(|(side_i, (side, count, color, rows))| view! {
                            <div style="display: flex; flex-direction: column; gap: 10px">
                                <span style="display: flex; justify-content: space-between; font-size: 14px">
                                    <span style="font-weight: 600">{side}</span>
                                    <span class="mono" style="font-size: 12px; color: #9AA3AF">{count}</span>
                                </span>
                                {rows.into_iter().enumerate().map(|(i, (p, w, ms))| {
                                    let delay = 0.2 + (side_i * 3 + i) as f64 * 0.1;
                                    view! {
                                        <div class="mono" style="display: grid; grid-template-columns: 40px minmax(0, 1fr) 64px; gap: 10px; align-items: center; font-size: 12px">
                                            <span style="color: #9AA3AF">{p}</span>
                                            <span style="height: 10px; border-radius: 5px; background: #0E1013; overflow: hidden">
                                                <span class="grow" style=format!("width: {w}; background: {color}; animation-delay: {delay:.1}s")></span>
                                            </span>
                                            <span style="text-align: right">{ms}</span>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                        }).collect_view()}
                        <span style="font-size: 13px; line-height: 1.5; color: #9AA3AF">"Commands load the aggregate, check invariants and append in one round trip. Queries read a single prepared row."</span>
                    </section>
                </div>
            </main>
        </div>
    }
}

/// One KPI tile.
#[component]
fn Kpi(
    label: &'static str,
    value: Signal<String>,
    sub: Signal<String>,
    ink: &'static str,
) -> impl IntoView {
    view! {
        <div class="kpi" style="background: #161A20; border: 1px solid #262C35; border-radius: 14px; padding: 18px; display: flex; flex-direction: column; gap: 6px">
            <span style="font-size: 13px; color: #9AA3AF">{label}</span>
            <span class="display tnum" style="font-weight: 600; font-size: 30px; letter-spacing: -0.02em">{value}</span>
            <span class="mono" style=format!("font-size: 12px; color: {ink}")>{sub}</span>
        </div>
    }
}

/// What a read model row shows.
#[derive(Clone, Copy, Debug, PartialEq)]
enum ProjectionState {
    /// Rebuilding, with progress in 0..1.
    Replaying(f64),
    /// Behind the head by this many events.
    Behind(u32),
    /// Rebuilt during this visit.
    Rebuilt,
    /// At the head.
    CaughtUp,
}

impl ProjectionState {
    fn of(replaying: Option<f64>, rebuilt: bool, lag: u32) -> Self {
        match (replaying, rebuilt, lag) {
            (Some(p), _, _) => Self::Replaying(p),
            (None, true, _) => Self::Rebuilt,
            (None, false, 0) => Self::CaughtUp,
            (None, false, n) => Self::Behind(n),
        }
    }
    fn label(self) -> String {
        match self {
            Self::Replaying(p) => format!("replaying {}%", (p * 100.0).round()),
            Self::Behind(n) => format!("{n} events behind"),
            Self::Rebuilt => "rebuilt · caught up".into(),
            Self::CaughtUp => "caught up".into(),
        }
    }
    /// The CSS modifier for the status text and progress bar.
    fn tone(self) -> &'static str {
        match self {
            Self::Replaying(_) => "busy",
            Self::Behind(_) => "lag",
            Self::Rebuilt | Self::CaughtUp => "",
        }
    }
    fn progress(self) -> f64 {
        match self {
            Self::Replaying(p) => p,
            _ => 1.0,
        }
    }
}

/// One simulated log row after `pos` (the design's `setInterval` feed).
fn simulated_row(rng: &mut Rng, pos: u64) -> LogRow {
    const PATTERNS: [(&str, &str, &str, &str); 8] = [
        (
            "Inventory",
            "inventory-SKU-",
            "StockReserved",
            "ItemAddedToCart",
        ),
        ("Ordering", "cart-", "ItemAddedToCart", "AddItemToCart"),
        ("Ordering", "order-", "OrderPlaced", "PlaceOrder"),
        ("Payments", "payment-", "PaymentCaptured", "CapturePayment"),
        (
            "Shipping",
            "shipment-",
            "ShipmentDispatched",
            "DispatchShipment",
        ),
        ("Catalog", "product-SKU-", "PriceChanged", "ChangePrice"),
        ("Customers", "customer-", "AddressChanged", "ChangeAddress"),
        (
            "Inventory",
            "inventory-SKU-",
            "ReservationExpired",
            "CartAbandoned",
        ),
    ];
    let (context, prefix, event, cause) = PATTERNS[rng.below(PATTERNS.len() as u64) as usize];
    let position = pos + 1 + rng.below(3);
    let id = if prefix.contains("SKU") {
        (1000 + rng.below(3000)).to_string()
    } else if prefix == "order-" {
        (10484 + position % 40).to_string()
    } else {
        rng.hex4()
    };
    LogRow {
        position,
        context,
        stream: format!("{prefix}{id}"),
        event,
        cause,
        append: format!("{:.2} ms", 0.24 + rng.next_f64() * 0.12),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_a_lagging_model_when_rebuilt_then_it_reports_caught_up() {
        assert_eq!(
            ProjectionState::of(None, false, 12).label(),
            "12 events behind"
        );
        assert_eq!(
            ProjectionState::of(Some(0.4), false, 12).label(),
            "replaying 40%"
        );
        assert_eq!(
            ProjectionState::of(None, true, 12).label(),
            "rebuilt · caught up"
        );
        assert_eq!(ProjectionState::of(None, false, 0).label(), "caught up");
    }

    #[test]
    fn simulated_rows_move_the_head_forward() {
        let mut rng = Rng::new(9);
        let mut pos = HEAD;
        for _ in 0..50 {
            let row = simulated_row(&mut rng, pos);
            assert!((pos + 1..=pos + 3).contains(&row.position));
            assert!(row.stream.starts_with(match row.context {
                "Inventory" => "inventory-SKU-",
                "Ordering" =>
                    if row.event == "OrderPlaced" {
                        "order-"
                    } else {
                        "cart-"
                    },
                "Payments" => "payment-",
                "Shipping" => "shipment-",
                "Catalog" => "product-SKU-",
                _ => "customer-",
            }));
            pos = row.position;
        }
    }
}
