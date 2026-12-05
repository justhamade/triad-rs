//! Order confirmation (`Order.dc.html`) with event-replay "time travel" in the drawer.
//!
//! In this mock stage the fold runs in the browser over [`mock::order_stream`]; the next stage
//! folds the real `order-{id}` stream on the server up to the chosen version.

use std::sync::Arc;

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use leptos_use_interval_fn::{UseIntervalFnOptions, use_interval_fn_with_options};
use leptos_use_timeout_fn::use_timeout_fn;

use super::PageMeta;
use crate::components::chrome::Logo;
use crate::components::icons::{PauseIcon, PlayIcon};
use crate::components::inspector::{InspectorBar, InspectorDrawer};
use crate::mock::{self, ORDER_FIELDS};
use crate::util::flip_class;

/// Whether a progress step is reached, read reactively.
type StepDone = Box<dyn Fn() -> bool + Send + Sync>;

/// Time between versions while auto-playing.
const PLAY_MS: u64 = 900;
/// Auto-play starts this long after the page loads.
const BOOT_MS: f64 = 700.0;

/// `/orders/:id`.
#[component]
pub fn OrderPage() -> impl IntoView {
    let params = use_params_map();
    let order_id = move || params.read().get("id").unwrap_or_default();

    let events = StoredValue::new(mock::order_stream());
    let last = events.with_value(Vec::len) - 1;

    let sel = RwSignal::new(0_usize);
    let playing = RwSignal::new(false);
    let flip = RwSignal::new(false);
    let insp = RwSignal::new(false);

    // Auto-play: one interval, paused when it reaches the last event or the user steps.
    let stop_player = StoredValue::new(None::<Arc<dyn Fn() + Send + Sync>>);
    let tick = move || {
        if sel.get_untracked() >= last {
            playing.set(false);
            stop_player.with_value(|stop| stop.as_ref().map(|f| f()));
            return;
        }
        sel.update(|s| *s += 1);
        flip.update(|f| *f = !*f);
    };
    let player = use_interval_fn_with_options(
        tick,
        PLAY_MS,
        UseIntervalFnOptions::default().immediate(false),
    );
    stop_player.set_value(Some(Arc::new(player.pause.clone())));

    let start = {
        let (pause, resume) = (player.pause.clone(), player.resume.clone());
        move |from_top: bool| {
            pause();
            playing.set(true);
            if from_top || sel.get_untracked() >= last {
                sel.set(0);
            }
            flip.update(|f| *f = !*f);
            resume();
        }
    };
    let stop = {
        let pause = player.pause.clone();
        move || {
            pause();
            playing.set(false);
        }
    };
    let go = {
        let stop = stop.clone();
        move |i: usize| {
            stop();
            sel.set(i);
            flip.update(|f| *f = !*f);
        }
    };

    let boot = {
        let start = start.clone();
        use_timeout_fn(move |_: ()| start(true), BOOT_MS)
    };
    Effect::new(move |_| (boot.start)(()));

    let state = Memo::new(move |_| events.with_value(|e| mock::fold_order(e, sel.get())));
    let changed = Memo::new(move |_| {
        events.with_value(|e| {
            e[sel.get()]
                .sets
                .iter()
                .map(|(k, _)| *k)
                .collect::<Vec<_>>()
        })
    });
    let status = move || state.with(|s| s[0].1);
    let rank = move || match status() {
        "Placed" => 0,
        "Confirmed" => 1,
        "Packed" => 2,
        "Shipped" => 3,
        _ => -1,
    };
    let steps: [(&'static str, &'static str, StepDone); 5] = [
        ("Placed", "Dec 4, 5:06 PM", Box::new(|| true)),
        ("Paid", "Card •••• 4242", Box::new(move || sel.get() >= 2)),
        ("Packed", "YVR-1 warehouse", Box::new(move || rank() >= 2)),
        ("Shipped", "[CARRIER]", Box::new(move || rank() >= 3)),
        ("Delivered", "Expected Tue, Dec 8", Box::new(|| false)),
    ];

    let toggle = {
        let (start, stop) = (start.clone(), stop.clone());
        move |_| {
            if playing.get_untracked() {
                stop()
            } else {
                start(false)
            }
        }
    };
    let (go_prev, go_next) = (go.clone(), go.clone());

    view! {
        <PageMeta title=format!("Pawtrace — Order {}", order_id()) theme="theme-store"/>
        <div class="store-page page-order">
            <header class="store-header">
                <div class="store-header-in split">
                    <Logo/>
                    <nav aria-label="Account" class="store-nav">
                        <a href="/">"Shop"</a>
                        <a href=move || format!("/orders/{}", order_id()) aria-current="page">"Orders"</a>
                        <a href="/inspector">"Inspector"</a>
                    </nav>
                </div>
            </header>

            <main style="max-width: 1280px; margin: 0 auto; padding: 32px 24px 48px; display: flex; flex-direction: column; gap: 28px">
                <div style="display: flex; flex-wrap: wrap; gap: 16px; justify-content: space-between; align-items: flex-end">
                    <div class="head-in" style="display: flex; gap: 18px; align-items: center">
                        <span style="width: 56px; height: 56px; border-radius: 28px; background: #E6F2EA; display: flex; align-items: center; justify-content: center; flex: none">
                            <svg aria-hidden="true" width="26" height="26" viewBox="0 0 24 24" fill="none" stroke="#23683F" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round"><path class="check" d="M5 12l5 5L20 7"></path></svg>
                        </span>
                        <span style="display: flex; flex-direction: column; gap: 6px">
                            <h1 class="display" style="margin: 0; font-weight: 700; font-size: 44px; letter-spacing: -0.03em; line-height: 1.05">"Thanks, Sam. It's on its way."</h1>
                            <span style="font-size: 14px; color: #5B6170">"Order #"{order_id}" · placed Dec 4, 5:06 PM"</span>
                        </span>
                    </div>
                    <span class="mono" style="font-size: 13px; background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 8px; padding: 8px 12px">
                        "stream order-"{order_id}" · "{last + 1}" events"
                    </span>
                </div>

                <section aria-label="Order progress" style="background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 18px; padding: 24px">
                    <ol style="list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fit, minmax(140px, 1fr)); gap: 12px">
                        {steps.into_iter().map(|(label, note, done)| {
                            let done = Arc::new(done);
                            let d2 = done.clone();
                            view! {
                                <li style="display: flex; flex-direction: column; gap: 10px">
                                    <span style="display: block; height: 6px; border-radius: 3px; background: #E3E5EA; overflow: hidden">
                                        <span class="fill" style=move || format!("transform: scaleX({})", if done() { 1 } else { 0 })></span>
                                    </span>
                                    <span style="display: flex; flex-direction: column; gap: 2px">
                                        <span class="step-label" class:done=move || d2()>{label}</span>
                                        <span style="font-size: 13px; color: #5B6170">{note}</span>
                                    </span>
                                </li>
                            }
                        }).collect_view()}
                    </ol>
                </section>

                <section aria-labelledby="items-h" style="display: flex; flex-wrap: wrap; gap: 24px">
                    <div style="flex: 2 1 420px; min-width: 0; background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 18px; padding: 24px; display: flex; flex-direction: column; gap: 16px">
                        <h2 id="items-h" class="display" style="margin: 0; font-size: 22px; font-weight: 600">"Items"</h2>
                        <div style="display: flex; gap: 14px; align-items: center"><span style="width: 56px; height: 56px; border-radius: 12px; background: #FDE7DA; flex: none"></span><span style="flex: 1; font-weight: 500">"Trailhead Salmon Kibble, 12 kg × 1"</span><span style="font-weight: 600">"$64.00"</span></div>
                        <div style="display: flex; gap: 14px; align-items: center"><span style="width: 56px; height: 56px; border-radius: 12px; background: #FBF0D9; flex: none"></span><span style="flex: 1; font-weight: 500">"Rope Tug Toy, Heavy-Duty × 1"</span><span style="font-weight: 600">"$14.50"</span></div>
                        <div style="border-top: 1px solid #EEF0F3; padding-top: 14px; display: flex; justify-content: space-between; font-weight: 600; font-size: 17px"><span>"Total paid"</span><span>"$82.43"</span></div>
                    </div>
                    <div style="flex: 1 1 280px; min-width: 0; background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 18px; padding: 24px; display: flex; flex-direction: column; gap: 10px; font-size: 15px">
                        <span class="display" style="font-size: 22px; font-weight: 600">"Delivery"</span>
                        <span>"Sam Rivera"<br/>"1200 Example Street"<br/>"Vancouver, BC V6B 0A1"</span>
                        <span style="color: #5B6170">"Standard · arrives Tue, Dec 8"</span>
                        <a class="btn btn-ghost" href="/" style="margin-top: 8px; display: inline-flex; align-items: center; justify-content: center; height: 48px; border-radius: 12px; border: 1px solid #D5D8DE; color: #14161A; text-decoration: none; font-weight: 600">"Keep shopping"</a>
                    </div>
                </section>
            </main>

            <InspectorDrawer open=insp ms="0.08 ms">
                <InspectorBar slot>
                    <span class="insp-kind">"REPLAY"</span>
                    <span class="insp-name">"ordering::Order @ v"{move || sel.get() + 1}</span>
                    <span class="insp-note">{move || sel.get() + 1}" of "{last + 1}" events folded"</span>
                </InspectorBar>
                <section aria-labelledby="replay-h" style="display: flex; flex-direction: column; gap: 22px">
                    <div style="display: flex; flex-wrap: wrap; gap: 16px; justify-content: space-between; align-items: flex-end">
                        <div style="display: flex; flex-direction: column; gap: 8px; max-width: 720px">
                            <h2 id="replay-h" class="insp-h2" style="font-size: 28px">"Replay this order to any point"</h2>
                            <p style="margin: 0; font-size: 15px; line-height: 1.55; color: #9AA3AF">"The Order aggregate holds no stored state. Pick an event and triad-rs folds the stream up to that version. The order progress on the page follows along."</p>
                        </div>
                        <div style="display: flex; gap: 8px">
                            <button type="button" class="btn btn-line line-btn" on:click=toggle>
                                {move || if playing.get() { view! { <PauseIcon/> }.into_any() } else { view! { <PlayIcon/> }.into_any() }}
                                {move || if playing.get() { "Pause" } else if sel.get() >= last { "Replay from v1" } else { "Play" }}
                            </button>
                            <button type="button" class="btn btn-line line-btn square" aria-label="Previous event" on:click=move |_| go_prev(sel.get_untracked().saturating_sub(1))>"←"</button>
                            <button type="button" class="btn btn-line line-btn square" aria-label="Next event" on:click=move |_| go_next((sel.get_untracked() + 1).min(last))>"→"</button>
                        </div>
                    </div>

                    <div style="display: flex; flex-wrap: wrap; gap: 20px; align-items: flex-start">
                        <ol aria-label=move || format!("Events in order-{}", order_id()) style="flex: 1 1 420px; min-width: 0; list-style: none; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 6px">
                            {events.with_value(|evs| evs.iter().cloned().enumerate().map(|(i, e)| {
                                let go = go.clone();
                                view! {
                                    <li>
                                        <button
                                            type="button"
                                            class="ev"
                                            class:on=move || sel.get() == i
                                            class:future={move || i > sel.get()}
                                            aria-pressed=move || (sel.get() == i).to_string()
                                            on:click=move |_| go(i)
                                        >
                                            <span style="color: #9AA3AF; width: 28px; flex: none">"v"{i + 1}</span>
                                            <span style="flex: 1; min-width: 0; display: flex; flex-direction: column; gap: 4px; text-align: left">
                                                <span style=format!("color: {}", e.color)>{e.name}</span>
                                                <span style="color: #9AA3AF; font-size: 12px; overflow: hidden; text-overflow: ellipsis; white-space: nowrap">{e.data}</span>
                                            </span>
                                            <span style="color: #9AA3AF; font-size: 12px; flex: none">{e.at}</span>
                                        </button>
                                    </li>
                                }
                            }).collect_view())}
                        </ol>

                        <div style="flex: 1 1 360px; min-width: 0; background: #161A20; border: 1px solid #262C35; border-radius: 16px; padding: 20px; display: flex; flex-direction: column; gap: 14px">
                            <div style="display: flex; justify-content: space-between; gap: 12px; align-items: baseline; flex-wrap: wrap">
                                <span style="font-weight: 600; font-size: 16px">"Order state at v"{move || sel.get() + 1}</span>
                                <span class="mono" style="font-size: 12px; color: #9AA3AF">"fold(events[0.."{move || sel.get() + 1}"])"</span>
                            </div>
                            <div class="mono" style="display: flex; flex-direction: column; font-size: 13px">
                                {ORDER_FIELDS.into_iter().enumerate().map(|(idx, field)| {
                                    let is_changed = move || changed.with(|c| c.contains(&field));
                                    view! {
                                        <div
                                            class=move || if is_changed() { flip_class(flip.get(), "flash-a", "flash-b") } else { "" }
                                            style="display: flex; justify-content: space-between; gap: 16px; padding: 9px 6px; margin: 0 -6px; border-radius: 6px; border-bottom: 1px solid #262C35"
                                        >
                                            <span style="color: #9AA3AF">{field}</span>
                                            <span class="val" class:changed=is_changed>{move || state.with(|s| s[idx].1)}</span>
                                        </div>
                                    }
                                }).collect_view()}
                            </div>
                            <span style="font-size: 13px; color: #9AA3AF; line-height: 1.5">"Fields that changed at this version are highlighted in orange."</span>
                        </div>
                    </div>
                </section>
            </InspectorDrawer>
        </div>
    }
}
