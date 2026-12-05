//! The admin tabs and the panels they are built from.

use std::collections::HashSet;

use leptos::prelude::*;
use leptos_use_media_query::use_media_query;
use leptos_use_raf_fn::{UseRafFnOptions, use_raf_fn_with_options};

use super::AdminState;
use crate::components::icons::path;
use crate::mock;
use crate::util::{flip_class, money_k};

/// Length of the KPI count-up.
const COUNT_UP_MS: f64 = 1100.0;
/// Pretend latency of drafting a purchase order.
const DRAFT_MS: u64 = 750;
/// Top of the revenue chart, in thousands of dollars.
const CHART_MAX_K: f64 = 20.0;

/// `/admin`: every panel.
#[component]
pub fn AdminOverview() -> impl IntoView {
    view! {
        <KpiPanel/>
        <FinancePanels/>
        <LivePanel/>
        <ErpPanels/>
        <CrmPanels/>
        <AnalyticsPanels/>
    }
}

/// `/admin/finance`.
#[component]
pub fn AdminFinance() -> impl IntoView {
    view! { <FinancePanels/> }
}

/// `/admin/inventory`.
#[component]
pub fn AdminInventory() -> impl IntoView {
    view! { <ErpPanels/> }
}

/// `/admin/customers`.
#[component]
pub fn AdminCustomers() -> impl IntoView {
    view! { <CrmPanels/> }
}

/// `/admin/analytics`.
#[component]
pub fn AdminAnalytics() -> impl IntoView {
    view! { <AnalyticsPanels/> }
}

/// A panel header row.
#[component]
fn PanelHead(
    id: &'static str,
    title: &'static str,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="panel-head">
            <h2 id=id>{title}</h2>
            {children.map(|c| c())}
        </div>
    }
}

// ------------------------------------------------------------------------------------- KPIs

/// Six KPI tiles that count up when the overview mounts (fade only with reduced motion).
#[component]
fn KpiPanel() -> impl IntoView {
    let progress = RwSignal::new(0.0_f64);
    let reduce = use_media_query("(prefers-reduced-motion: reduce)");
    let started = StoredValue::new(None::<f64>);
    let raf = use_raf_fn_with_options(
        move |args| {
            let t0 = started.with_value(|s| *s).unwrap_or(args.timestamp);
            started.set_value(Some(t0));
            let p = ((args.timestamp - t0) / COUNT_UP_MS).min(1.0);
            progress.set(1.0 - (1.0 - p).powi(4));
        },
        UseRafFnOptions::default().immediate(false),
    );
    let (pause, resume) = (raf.pause.clone(), raf.resume.clone());
    Effect::new(move |_| {
        if reduce.get() {
            pause();
            progress.set(1.0);
        } else if progress.get_untracked() < 1.0 {
            resume();
        }
    });
    let pause = raf.pause.clone();
    Effect::new(move |_| {
        if progress.get() >= 1.0 {
            pause();
        }
    });

    view! {
        <section class="stat-grid" aria-label="Key figures" style="grid-template-columns: repeat(auto-fit, minmax(170px, 1fr))">
            {mock::kpi_view().into_iter().map(|k| view! {
                <div class="stat" style="padding: 16px 18px; gap: 6px">
                    <span class="stat-label">{k.label}</span>
                    <span class="stat-value" style="font-size: 24px">{move || k.at(progress.get())}</span>
                    <span class=format!("delta {}", k.tone)>{k.delta}</span>
                </div>
            }).collect_view()}
        </section>
    }
}

// ---------------------------------------------------------------------------------- Finance

#[component]
fn FinancePanels() -> impl IntoView {
    let days = mock::revenue_by_day();
    let today = days.len() - 1;
    let hover = RwSignal::new(today);
    let hovering = RwSignal::new(false);
    let days = StoredValue::new(days);
    let day = move |i: usize| days.with_value(|d| d[i]);

    view! {
        <div class="row-flex">
            <section class="panel" aria-labelledby="rev-h" style="flex: 3 1 480px">
                <PanelHead id="rev-h" title="Net revenue · last 14 days">
                    <span aria-live="polite" class="panel-note">
                        <span class="tnum" style="font-weight: 600; color: #101828">{move || money_k(day(hover.get()).1)}</span>
                        " · "{move || { let i = hover.get(); format!("{}{}", day(i).0, if i == today { " (today, so far)" } else { "" }) }}
                    </span>
                </PanelHead>
                <div style="padding: 18px; display: flex; gap: 8px">
                    <div aria-hidden="true" class="tnum" style="display: flex; flex-direction: column; justify-content: space-between; height: 200px; font-size: 11px; color: #667085; text-align: right; width: 34px; flex: none">
                        <span>"$20k"</span><span>"$10k"</span><span>"$0"</span>
                    </div>
                    <div style="flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 6px">
                        <div class="bars" on:mouseleave=move |_| { hover.set(today); hovering.set(false); }>
                            {(0..=today).map(|i| {
                                let (label, v) = day(i);
                                let h = format!("{:.1}%", v / CHART_MAX_K * 100.0);
                                let on = move || hovering.get() && hover.get() == i;
                                let pick = move || { hover.set(i); hovering.set(true); };
                                let aria = format!("{label}, {}{}", money_k(v), if i == today { ", today so far" } else { "" });
                                view! {
                                    <button type="button" class="bar-btn" aria-label=aria on:mouseenter=move |_| pick() on:focus=move |_| pick()>
                                        <span class="tip" class:on=on aria-hidden="true" style=format!("bottom: calc({h} + 6px)")>{money_k(v)}</span>
                                        <span class="grow-y" style=format!("height: {h}; animation-delay: {:.2}s", 0.1 + i as f64 * 0.03)>
                                            <span
                                                class="bar-fill"
                                                class:today=i == today
                                                class:hot=on
                                                class:dim=move || hovering.get() && hover.get() != i
                                            ></span>
                                        </span>
                                    </button>
                                }
                            }).collect_view()}
                        </div>
                        <div aria-hidden="true" style="display: flex; justify-content: space-between; font-size: 11px; color: #667085">
                            <span>"Nov 21"</span><span>"Nov 28"</span><span>"Dec 4 (today, so far)"</span>
                        </div>
                    </div>
                </div>
            </section>

            <section class="panel" aria-labelledby="pl-h" style="flex: 2 1 340px">
                <PanelHead id="pl-h" title="Profit and loss · MTD"><a class="panel-link" href="/admin/finance">"Open ledger"</a></PanelHead>
                <div style="padding: 6px 18px 12px; display: flex; flex-direction: column; font-size: 14px">
                    {
                        let rows = mock::profit_and_loss();
                        let n = rows.len();
                        rows.into_iter().enumerate().map(|(i, (k, v, sum))| view! {
                            <div class="pl-row" class:sum=sum class:last=i + 1 == n style=format!("animation-delay: {:.2}s", 0.2 + i as f64 * 0.05)>
                                <span>{k}</span><span class="tnum">{v}</span>
                            </div>
                        }).collect_view()
                    }
                </div>
            </section>
        </div>

        <div class="row-flex">
            <section class="panel" aria-labelledby="cash-h" style="flex: 1 1 320px">
                <PanelHead id="cash-h" title="Cash and tax"/>
                <dl style="margin: 0; padding: 4px 18px 10px; display: flex; flex-direction: column; font-size: 14px">
                    {
                        let rows = mock::cash_and_tax();
                        let n = rows.len();
                        rows.into_iter().enumerate().map(|(i, (label, note, amt))| {
                            let border = if i + 1 < n { "border-bottom: 1px solid #F2F4F7;" } else { "" };
                            view! {
                                <div style=format!("display: flex; justify-content: space-between; gap: 12px; padding: 10px 0; {border}")>
                                    <dt style="color: #475467">{label}" "<span style="color: #667085">{note}</span></dt>
                                    <dd class="tnum" style="margin: 0; font-weight: 600">{amt}</dd>
                                </div>
                            }
                        }).collect_view()
                    }
                </dl>
            </section>

            <section class="panel" aria-labelledby="je-h" style="flex: 2 1 440px">
                <PanelHead id="je-h" title="Recent journal entries"><span class="panel-note">"Posted automatically · corrections by reversal only"</span></PanelHead>
                <div class="a-table-box">
                    <table class="a-table" style="min-width: 520px">
                        <thead><tr><th scope="col">"Source"</th><th scope="col">"Debit"</th><th scope="col">"Credit"</th><th scope="col" class="r">"Amount"</th></tr></thead>
                        <tbody>
                            {mock::journal_entries().into_iter().map(|(src, dr, cr, amt)| view! {
                                <tr class="row"><td>{src}</td><td class="mute">{dr}</td><td class="mute">{cr}</td><td class="r">{amt}</td></tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </section>
        </div>
    }
}

// ------------------------------------------------------------------------------------ Live

#[component]
fn LivePanel() -> impl IntoView {
    let s = expect_context::<AdminState>();
    let newest = Memo::new(move |_| s.feed.with(|f| f.first().map(|r| r.id)));
    view! {
        <section class="panel" aria-labelledby="live-h">
            <div class="panel-head" style="gap: 10px">
                <div style="display: flex; gap: 12px; align-items: center; flex-wrap: wrap">
                    <h2 id="live-h">"Store activity"</h2>
                    <span style="display: flex; gap: 6px; align-items: center; font-size: 12px; color: #475467">
                        <span class="live-dot" class:on=s.live class:ping=s.live></span>
                        {move || if s.live.get() { "Updating live" } else { "Paused" }}
                    </span>
                </div>
                <div style="display: flex; gap: 18px; align-items: center; flex-wrap: wrap; font-size: 13px; color: #475467">
                    <span>"Shoppers online "<strong class="tnum" style="color: #101828">{s.online}</strong></span>
                    <span>"Open carts "<strong class="tnum" style="color: #101828">{s.carts}</strong></span>
                    <button type="button" class="btn btn-small" on:click=move |_| s.live.update(|l| *l = !*l) aria-pressed=move || (!s.live.get()).to_string()>
                        {move || if s.live.get() { "Pause updates" } else { "Resume updates" }}
                    </button>
                </div>
            </div>
            <div class="a-table-box">
                <table class="a-table" style="min-width: 560px; font-variant-numeric: normal">
                    <thead><tr><th scope="col" style="width: 80px">"Time"</th><th scope="col">"Activity"</th><th scope="col">"Reference"</th><th scope="col">"Area"</th></tr></thead>
                    <tbody>
                        <For each=move || s.feed.get() key=|r| r.id let:r>
                            <tr class={move || if s.ticks.get() > 0 && newest.get() == Some(r.id) { flip_class(s.flip.get(), "row-a", "row-b") } else { "" }}>
                                <td class="tnum" style="padding-top: 9px; padding-bottom: 9px; color: #667085">{r.at.clone()}</td>
                                <td style="padding-top: 9px; padding-bottom: 9px">
                                    <span style="display: flex; gap: 8px; align-items: center">
                                        <span style=format!("width: 6px; height: 6px; border-radius: 3px; background: {}; flex: none", r.dot)></span>
                                        {r.label}
                                    </span>
                                </td>
                                <td class="mute" style="padding-top: 9px; padding-bottom: 9px">{r.detail.clone()}</td>
                                <td style="padding-top: 9px; padding-bottom: 9px"><span class="pill-tag tone-neutral">{r.area}</span></td>
                            </tr>
                        </For>
                    </tbody>
                </table>
            </div>
        </section>
    }
}

// --------------------------------------------------------------------------- ERP (inventory)

#[component]
fn ErpPanels() -> impl IntoView {
    let s = expect_context::<AdminState>();
    let drafted = RwSignal::new(HashSet::<&'static str>::new());
    let busy = RwSignal::new(HashSet::<&'static str>::new());

    view! {
        <div class="row-flex">
            <section class="panel" aria-labelledby="re-h" style="flex: 3 1 520px">
                <PanelHead id="re-h" title="Below reorder point"><span class="pill-tag tone-bad">"4 items need action"</span></PanelHead>
                <div class="a-table-box">
                    <table class="a-table" style="min-width: 640px">
                        <thead><tr>
                            <th scope="col">"Item"</th><th scope="col" class="r">"Available"</th><th scope="col" class="r">"Reorder at"</th>
                            <th scope="col">"Supplier"</th><th scope="col" class="r">"Action"</th>
                        </tr></thead>
                        <tbody>
                            {mock::reorder_queue().into_iter().map(|r| {
                                let is_busy = move || busy.with(|b| b.contains(r.sku));
                                let is_done = move || drafted.with(|d| d.contains(r.sku));
                                let act = move |_| {
                                    if is_busy() { return; }
                                    if is_done() { drafted.update(|d| { d.remove(r.sku); }); return; }
                                    busy.update(|b| { b.insert(r.sku); });
                                    set_timeout(move || {
                                        busy.try_update(|b| { b.remove(r.sku); });
                                        drafted.try_update(|d| { d.insert(r.sku); });
                                        s.show_toast.run((
                                            format!("Purchase order {} drafted", r.po),
                                            format!("{} · {} units of {}. Awaiting approval.", r.supplier, r.point * 2 - r.available, r.sku),
                                        ));
                                    }, std::time::Duration::from_millis(DRAFT_MS));
                                };
                                let tone = if r.available <= 5 { "tone-bad" } else { "tone-warn" };
                                view! {
                                    <tr class="row">
                                        <td><span style="display: flex; flex-direction: column; gap: 2px"><span style="font-weight: 500">{r.name}</span><span style="font-size: 12px; color: #667085">{r.sku}" · "{r.warehouse}</span></span></td>
                                        <td class="r"><span class=format!("pill-tag {tone}") style="font-size: 14px; font-weight: 600">{r.available}</span></td>
                                        <td class="r mute">{r.point}</td>
                                        <td class="mute">{r.supplier}</td>
                                        <td class="r">
                                            <button type="button" class="btn btn-small" class:drafted=is_done on:click=act disabled=is_busy>
                                                <span style="display: inline-flex; gap: 6px; align-items: center">
                                                    <Show when=is_busy>
                                                        <svg class="spin" aria-hidden="true" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round"><path d=path::SPIN></path></svg>
                                                    </Show>
                                                    <Show when=is_done>
                                                        <svg class="pop" aria-hidden="true" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d=path::CHECK></path></svg>
                                                    </Show>
                                                    {move || if is_busy() { "Drafting…".to_string() } else if is_done() { format!("{} drafted", r.po) } else { "Draft PO".to_string() }}
                                                </span>
                                            </button>
                                        </td>
                                    </tr>
                                }
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </section>

            <section class="panel" aria-labelledby="po-h" style="flex: 2 1 340px">
                <PanelHead id="po-h" title="Purchase orders"><a class="panel-link" href="/admin/inventory">"View all"</a></PanelHead>
                <div style="display: flex; flex-direction: column">
                    {mock::purchase_order_view().into_iter().map(|(id, who, amt, status, tone)| view! {
                        <div class="row" style="display: flex; gap: 12px; align-items: center; padding: 11px 18px; border-bottom: 1px solid #F2F4F7">
                            <span style="flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 2px">
                                <span style="font-weight: 600; font-size: 14px">{id}</span>
                                <span style="font-size: 12px; color: #667085">{who}</span>
                            </span>
                            <span class="tnum" style="font-size: 14px">{amt}</span>
                            <span class=format!("pill-tag {tone}") style="min-width: 72px; text-align: center">{status}</span>
                        </div>
                    }).collect_view()}
                </div>
                <div style="padding: 12px 18px; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; font-size: 13px; color: #475467">
                    <span>"YVR-1 fill rate "<strong class="tnum" style="display: block; font-size: 18px; color: #101828">"98.6%"</strong></span>
                    <span>"YYC-1 fill rate "<strong class="tnum" style="display: block; font-size: 18px; color: #101828">"97.9%"</strong></span>
                </div>
            </section>
        </div>
    }
}

// ------------------------------------------------------------------------------ CRM (people)

#[component]
fn CrmPanels() -> impl IntoView {
    view! {
        <section class="stat-grid" aria-label="Customer segments" style="grid-template-columns: repeat(auto-fit, minmax(180px, 1fr))">
            {mock::segments().into_iter().map(|(label, value, note)| view! {
                <div class="stat" style="padding: 14px 18px; gap: 4px">
                    <span class="stat-label">{label}</span>
                    <span class="stat-value" style="font-size: 22px">{value}</span>
                    <span style="font-size: 12px; color: #667085">{note}</span>
                </div>
            }).collect_view()}
        </section>
        <div class="row-flex">
            <section class="panel" aria-labelledby="cust-h" style="flex: 3 1 520px">
                <PanelHead id="cust-h" title="Customer accounts"><a class="panel-link" href="/admin/customers">"View all 18,240"</a></PanelHead>
                <div class="a-table-box">
                    <table class="a-table" style="min-width: 600px">
                        <thead><tr>
                            <th scope="col">"Customer"</th><th scope="col">"Pets"</th><th scope="col">"Segment"</th>
                            <th scope="col" class="r">"Lifetime value"</th><th scope="col">"Last order"</th>
                        </tr></thead>
                        <tbody>
                            {mock::customer_360_view().into_iter().map(|c| view! {
                                <tr class="row">
                                    <td><span style="display: flex; gap: 10px; align-items: center">
                                        <span style="width: 28px; height: 28px; border-radius: 14px; background: #EAECF0; color: #344054; display: flex; align-items: center; justify-content: center; font-size: 11px; font-weight: 600; flex: none">{c.initials}</span>
                                        <span style="font-weight: 500">{c.name}</span>
                                    </span></td>
                                    <td class="mute">{c.pets}</td>
                                    <td><span class=format!("pill-tag {}", c.tone())>{c.segment}</span></td>
                                    <td class="r">{c.ltv}</td>
                                    <td class="mute">{c.last}</td>
                                </tr>
                            }).collect_view()}
                        </tbody>
                    </table>
                </div>
            </section>
            <section class="panel" aria-labelledby="tix-h" style="flex: 2 1 320px">
                <PanelHead id="tix-h" title="Open support cases"><span class="pill-tag tone-warn">"3 open"</span></PanelHead>
                {mock::ticket_queue_view().into_iter().map(|(subject, age, who, link)| view! {
                    <div class="row" style="display: flex; flex-direction: column; gap: 4px; padding: 12px 18px; border-bottom: 1px solid #F2F4F7">
                        <span style="display: flex; justify-content: space-between; gap: 10px">
                            <span style="font-weight: 500; font-size: 14px">{subject}</span>
                            <span style="font-size: 12px; color: #667085; flex: none">{age}</span>
                        </span>
                        <span style="font-size: 13px; color: #475467">{who}" · "{link}</span>
                    </div>
                }).collect_view()}
                <p style="margin: 0; padding: 12px 18px; font-size: 13px; color: #475467; line-height: 1.5">"Agents see the full order history from any case, so delivery questions are answered from the record."</p>
            </section>
        </div>
    }
}

// ------------------------------------------------------------------------------- Analytics

#[component]
fn AnalyticsPanels() -> impl IntoView {
    view! {
        <div class="row-flex">
            <section class="panel" aria-labelledby="fun-h" style="flex: 3 1 480px">
                <PanelHead id="fun-h" title="Conversion funnel · this week"><span class="panel-note">"5.95% of sessions ordered · 15.8% checkout abandonment"</span></PanelHead>
                <div style="padding: 16px 18px; display: flex; flex-direction: column; gap: 12px">
                    {mock::funnel_view().into_iter().enumerate().map(|(i, (step, n, pct))| view! {
                        <div style="display: grid; grid-template-columns: minmax(120px, 150px) minmax(0, 1fr) 112px; gap: 12px; align-items: center; font-size: 14px">
                            <span style="color: #475467">{step}</span>
                            <span style="height: 20px; background: #F2F4F7; border-radius: 0 3px 3px 0">
                                <span class="grow-x" style=format!("height: 20px; width: {pct}; background: #175CD3; border-radius: 0 3px 3px 0; animation-delay: {:.2}s", 0.1 + i as f64 * 0.06)></span>
                            </span>
                            <span class="tnum" style="text-align: right"><span style="font-weight: 600">{n}</span>" "<span style="color: #667085; font-size: 12px">{pct}</span></span>
                        </div>
                    }).collect_view()}
                </div>
            </section>
            <section class="panel" aria-labelledby="top-h" style="flex: 2 1 360px">
                <PanelHead id="top-h" title="Top products · MTD"/>
                <table class="a-table">
                    <thead><tr><th scope="col">"Product"</th><th scope="col" class="r">"Units"</th><th scope="col" class="r">"Revenue"</th></tr></thead>
                    <tbody>
                        {mock::top_products().into_iter().map(|(name, units, rev)| view! {
                            <tr class="row"><td style="font-weight: 500">{name}</td><td class="r mute">{units}</td><td class="r" style="font-weight: 600">{rev}</td></tr>
                        }).collect_view()}
                    </tbody>
                </table>
            </section>
        </div>
    }
}
