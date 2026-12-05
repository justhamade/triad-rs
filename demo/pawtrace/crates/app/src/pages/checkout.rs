//! Checkout (`Checkout.dc.html`) with the animated CheckoutSaga in the inspector drawer.

use std::sync::Arc;

use leptos::prelude::*;
use leptos_use_interval_fn::{UseIntervalFnOptions, use_interval_fn_with_options};
use leptos_use_timeout_fn::use_timeout_fn;

use super::PageMeta;
use crate::components::chrome::Logo;
use crate::components::icons::{Icon, PlayIcon, path};
use crate::components::inspector::{InspectorBar, InspectorDrawer};
use crate::mock::{self, COMPENSATION, GST};
use crate::util::{flip_class, money};

/// Time between saga steps.
const STEP_MS: u64 = 720;
/// Delay before the saga starts playing when the drawer is first opened.
const BOOT_MS: f64 = 450.0;
/// Index of the payment step (where a declined card stops the saga).
const PAYMENT_STEP: i32 = 2;

/// The state of one saga step card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepState {
    Pending,
    Active,
    Done,
    Failed,
    Skipped,
}

impl StepState {
    fn of(i: i32, step: i32, fail: bool) -> Self {
        if fail && i == PAYMENT_STEP && step >= PAYMENT_STEP {
            StepState::Failed
        } else if fail && i > PAYMENT_STEP && step >= PAYMENT_STEP {
            StepState::Skipped
        } else if i < step {
            StepState::Done
        } else if i == step {
            StepState::Active
        } else {
            StepState::Pending
        }
    }
    fn class(self) -> &'static str {
        match self {
            StepState::Pending => "sg",
            StepState::Active => "sg active",
            StepState::Done => "sg done",
            StepState::Failed => "sg failed",
            StepState::Skipped => "sg skipped",
        }
    }
}

/// `/checkout`.
#[component]
pub fn CheckoutPage() -> impl IntoView {
    let ship = RwSignal::new(0_usize);
    let flip = RwSignal::new(false);
    let touched = RwSignal::new(false);
    let step = RwSignal::new(-1_i32);
    let fail = RwSignal::new(false);
    let comp = RwSignal::new(-1_i32);
    let insp = RwSignal::new(false);

    let options = mock::delivery_options();
    let subtotal: f64 = mock::cart_lines().iter().map(|l| l.total).sum();
    let ship_price = Memo::new(move |_| mock::delivery_options()[ship.get()].price);
    let tax = Memo::new(move |_| (subtotal + ship_price.get()) * GST);
    let total = move || money(subtotal + ship_price.get() + tax.get());

    // The saga player: one interval, started on Play, stopped when the run ends.
    let stop_player = StoredValue::new(None::<Arc<dyn Fn() + Send + Sync>>);
    let tick = move || {
        let s = step.get_untracked();
        let done = if fail.get_untracked() && s >= PAYMENT_STEP {
            let c = comp.get_untracked();
            if c < COMPENSATION.len() as i32 - 1 {
                comp.set(c + 1);
            }
            c + 1 >= COMPENSATION.len() as i32 - 1
        } else {
            if s < 5 {
                step.set(s + 1);
            }
            s + 1 >= 5
        };
        if done {
            stop_player.with_value(|stop| stop.as_ref().map(|f| f()));
        }
    };
    let player = use_interval_fn_with_options(
        tick,
        STEP_MS,
        UseIntervalFnOptions::default().immediate(false),
    );
    stop_player.set_value(Some(Arc::new(player.pause.clone())));
    let play = {
        let pause = player.pause.clone();
        let resume = player.resume.clone();
        move |declined: bool| {
            pause();
            step.set(0);
            fail.set(declined);
            comp.set(-1);
            resume();
        }
    };

    let boot = {
        let play = play.clone();
        use_timeout_fn(move |_: ()| play(false), BOOT_MS)
    };
    let on_toggle = {
        let start = boot.start.clone();
        let stop = boot.stop.clone();
        Callback::new(move |opening: bool| {
            stop();
            if opening && step.get_untracked() == -1 {
                start(());
            }
        })
    };

    let track_scale = move || {
        let s = step.get();
        if fail.get() && s >= PAYMENT_STEP {
            0.5
        } else {
            f64::from(s.clamp(0, 5)) / 5.0
        }
    };
    let track_class = move || {
        if fail.get() && step.get() >= PAYMENT_STEP {
            "track-fill fail"
        } else if step.get() >= 5 {
            "track-fill done"
        } else {
            "track-fill"
        }
    };

    let play_ok = play.clone();
    let play_fail = play;

    view! {
        <PageMeta title="Pawtrace — Checkout".into() theme="theme-store"/>
        <div class="store-page page-checkout">
            <header class="store-header">
                <div class="store-header-in split">
                    <Logo/>
                    <ol aria-label="Checkout steps" style="list-style: none; margin: 0; padding: 0; display: flex; flex-wrap: wrap; gap: 8px; font-size: 14px; font-weight: 500">
                        <li style="display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-radius: 999px; background: #E6F2EA; color: #23683F">"1 Cart"</li>
                        <li aria-current="step" style="display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-radius: 999px; background: #14161A; color: #FFFFFF">"2 Details"</li>
                        <li style="display: flex; align-items: center; gap: 8px; padding: 8px 12px; border-radius: 999px; background: #EEF0F3; color: #4A505C">"3 Confirmation"</li>
                    </ol>
                    <span class="mono" style="font-size: 12px; color: #5B6170">"cart-7f3a · v6"</span>
                </div>
            </header>

            <main style="max-width: 1280px; margin: 0 auto; padding: 32px 24px 48px; display: flex; flex-direction: column; gap: 32px">
                <div style="display: flex; flex-wrap: wrap; gap: 32px; align-items: flex-start">
                    <form style="flex: 999 1 560px; min-width: 0; display: flex; flex-direction: column; gap: 24px" on:submit=|ev| ev.prevent_default()>
                        <h1 class="display" style="margin: 0; font-weight: 700; font-size: 40px; letter-spacing: -0.025em">"Checkout"</h1>

                        <Card id="c-h" title="Contact">
                            <label class="field">"Email"<input type="email" value="sam@example.com"/></label>
                        </Card>

                        <Card id="s-h" title="Shipping address">
                            <div style="display: grid; grid-template-columns: repeat(auto-fill, minmax(220px, 1fr)); gap: 14px">
                                <label class="field">"First name"<input type="text" value="Sam"/></label>
                                <label class="field">"Last name"<input type="text" value="Rivera"/></label>
                            </div>
                            <label class="field">"Street address"<input type="text" value="1200 Example Street"/></label>
                            <div style="display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 14px">
                                <label class="field">"City"<input type="text" value="Vancouver"/></label>
                                <label class="field">"Province"<input type="text" value="BC"/></label>
                                <label class="field">"Postal code"<input type="text" value="V6B 0A1"/></label>
                            </div>
                        </Card>

                        <section class="card" aria-labelledby="d-h" style="background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 18px; padding: 24px; display: flex; flex-direction: column; gap: 12px">
                            <h2 id="d-h" style="margin: 0; font-size: 18px; font-weight: 600">"Delivery"</h2>
                            {options.into_iter().enumerate().map(|(i, o)| view! {
                                <label class="ship" class:on=move || ship.get() == i>
                                    <input
                                        type="radio"
                                        name="ship"
                                        prop:checked=move || ship.get() == i
                                        on:change=move |_| { ship.set(i); flip.update(|f| *f = !*f); touched.set(true); }
                                        style="width: 20px; height: 20px; accent-color: #C2410C; margin: 0"
                                    />
                                    <span style="flex: 1; display: flex; flex-direction: column; gap: 2px">
                                        <span style="font-weight: 600; font-size: 15px">{o.name}</span>
                                        <span style="font-size: 13px; color: #5B6170">{o.eta}</span>
                                    </span>
                                    <span style="font-weight: 600">{if o.price > 0.0 { money(o.price) } else { "Free".to_string() }}</span>
                                </label>
                            }).collect_view()}
                        </section>

                        <section class="card" aria-labelledby="p-h" style="background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 18px; padding: 24px; display: flex; flex-direction: column; gap: 16px">
                            <div style="display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap">
                                <h2 id="p-h" style="margin: 0; font-size: 18px; font-weight: 600">"Payment"</h2>
                                <span style="font-size: 13px; color: #9A3412; background: #FDE7DA; padding: 6px 10px; border-radius: 6px; font-weight: 500">"Demo mode · test card only, nothing is charged"</span>
                            </div>
                            <label class="field">"Card number"<input type="text" class="mono" value="4242 4242 4242 4242"/></label>
                            <div style="display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: 14px">
                                <label class="field">"Expiry"<input type="text" value="12 / 30"/></label>
                                <label class="field">"CVC"<input type="text" value="123"/></label>
                            </div>
                        </section>
                    </form>

                    <aside aria-labelledby="sum-h" style="flex: 1 1 360px; min-width: 0; background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 18px; padding: 24px; display: flex; flex-direction: column; gap: 18px">
                        <h2 id="sum-h" class="display" style="margin: 0; font-size: 22px; font-weight: 600">"Order summary"</h2>
                        {mock::cart_lines().into_iter().map(|l| view! {
                            <div style="display: flex; gap: 14px; align-items: center">
                                <span style=format!("width: 64px; height: 64px; border-radius: 12px; background: {}; flex: none", l.tint)></span>
                                <span style="flex: 1; display: flex; flex-direction: column; gap: 2px">
                                    <span style="font-weight: 600; font-size: 15px">{l.name}</span>
                                    <span style="font-size: 13px; color: #5B6170">{l.detail}</span>
                                </span>
                                <span style="font-weight: 600">{money(l.total)}</span>
                            </div>
                        }).collect_view()}
                        <div style="border-top: 1px solid #EEF0F3; padding-top: 14px; display: flex; flex-direction: column; gap: 10px; font-size: 15px">
                            <div style="display: flex; justify-content: space-between"><span style="color: #4A505C">"Subtotal"</span><span>{money(subtotal)}</span></div>
                            <div style="display: flex; justify-content: space-between"><span style="color: #4A505C">"Delivery"</span><span>{move || if ship_price.get() > 0.0 { money(ship_price.get()) } else { "Free".to_string() }}</span></div>
                            <div style="display: flex; justify-content: space-between"><span style="color: #4A505C">"GST 5%"</span><span>{move || money(tax.get())}</span></div>
                        </div>
                        <div style="border-top: 1px solid #EEF0F3; padding-top: 14px; display: flex; justify-content: space-between; align-items: baseline">
                            <span style="font-weight: 600; font-size: 17px">"Total"</span>
                            <span class="display tnum" style="font-weight: 700; font-size: 30px; overflow: hidden">
                                <span class=move || if touched.get() { flip_class(flip.get(), "tick-a", "tick-b") } else { "" }>{total}</span>
                            </span>
                        </div>
                        <a class="btn btn-primary" href="/orders/10482" style="display: flex; align-items: center; justify-content: center; gap: 10px; height: 56px; border-radius: 12px; background: #C2410C; color: #FFFFFF; text-decoration: none; font-weight: 600; font-size: 17px">
                            "Place order"
                            <Icon d=path::ARROW class="arrow"/>
                        </a>
                        <span class="mono" style="font-size: 12px; color: #5B6170; line-height: 1.6">"Sends PlaceOrder { cart: \"cart-7f3a\" } with an idempotency key, so a double click never creates two orders."</span>
                    </aside>
                </div>
            </main>

            <InspectorDrawer open=insp on_toggle ms="1.2 ms">
                <InspectorBar slot>
                    <span class="insp-kind cmd">"COMMAND"</span>
                    <span class="insp-name">"ordering::SelectDelivery"</span>
                    <span class="insp-note">"Open to watch the checkout saga"</span>
                </InspectorBar>
                <section aria-labelledby="saga-h" style="display: flex; flex-direction: column; gap: 22px">
                    <div style="display: flex; flex-wrap: wrap; gap: 20px; justify-content: space-between; align-items: flex-end">
                        <div style="display: flex; flex-direction: column; gap: 10px; max-width: 720px">
                            <h2 id="saga-h" class="insp-h2" style="font-size: 30px">"What happens when you press Place order"</h2>
                            <p style="margin: 0; font-size: 15px; line-height: 1.6; color: #9AA3AF">"The CheckoutSaga coordinates four bounded contexts. None of them share a database transaction: the saga reacts to each event, sends the next command, and compensates if a step fails."</p>
                        </div>
                        <div style="display: flex; gap: 10px; flex-wrap: wrap">
                            <button type="button" class="btn btn-line line-btn" on:click=move |_| play_ok(false)><PlayIcon/>"Play happy path"</button>
                            <button type="button" class="btn btn-line line-btn" on:click=move |_| play_fail(true)><Icon d=path::X size=16/>"Simulate a declined card"</button>
                        </div>
                    </div>
                    <div style="display: flex; flex-direction: column; gap: 12px">
                        <div aria-hidden="true" class="track">
                            <div class=track_class style=move || format!("transform: scaleX({})", track_scale())></div>
                        </div>
                        <ol style="list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 12px">
                            {mock::saga_steps().into_iter().enumerate().map(|(i, s)| {
                                let i = i as i32;
                                let state = Memo::new(move |_| StepState::of(i, step.get(), fail.get()));
                                view! {
                                    <li class=move || state.get().class()>
                                        <span style="display: flex; justify-content: space-between; gap: 8px; font-size: 12px; color: #9AA3AF">
                                            <span>"Step "{i + 1}</span><span>{s.context}</span>
                                        </span>
                                        <span class="mono" style="font-size: 13px; color: #FB923C">{s.command}</span>
                                        <span aria-hidden="true" style="color: #4A505C">"↓"</span>
                                        <span class="sg-ev">{move || if state.get() == StepState::Failed { "PaymentDeclined" } else { s.event }}</span>
                                        <span class="sg-status">
                                            <Show when=move || state.get() == StepState::Active>
                                                <svg class="spin" aria-hidden="true" width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round"><path d=path::SPIN></path></svg>
                                            </Show>
                                            {move || match state.get() {
                                                StepState::Pending => "Waiting".to_string(),
                                                StepState::Active => "Running".to_string(),
                                                StepState::Done => format!("Done · {}", s.ms),
                                                StepState::Failed => "PaymentDeclined".to_string(),
                                                StepState::Skipped => "Not sent".to_string(),
                                            }}
                                        </span>
                                    </li>
                                }
                            }).collect_view()}
                        </ol>
                    </div>
                    <div aria-live="polite" class="comp-box" class:hot={move || comp.get() >= 0}>
                        <span class="mono" style="color: #FBBF24">"If PaymentDeclined"</span>
                        {COMPENSATION.into_iter().enumerate().map(|(i, label)| {
                            let lit = move || fail.get() && comp.get() >= i as i32;
                            view! {
                                <span aria-hidden="true" style="color: #4A505C">"→"</span>
                                <span class="chip" class:lit=lit class:first=i == 0>{label}</span>
                            }
                        }).collect_view()}
                    </div>
                </section>
            </InspectorDrawer>
        </div>
    }
}

/// A white checkout form card with a heading.
#[component]
fn Card(id: &'static str, title: &'static str, children: Children) -> impl IntoView {
    view! {
        <section class="card" aria-labelledby=id style="background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 18px; padding: 24px; display: flex; flex-direction: column; gap: 16px">
            <h2 id=id style="margin: 0; font-size: 18px; font-weight: 600">{title}</h2>
            {children()}
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn happy_path_states() {
        assert_eq!(StepState::of(0, -1, false), StepState::Pending);
        assert_eq!(StepState::of(0, 1, false), StepState::Done);
        assert_eq!(StepState::of(1, 1, false), StepState::Active);
        assert_eq!(StepState::of(4, 5, false), StepState::Done);
    }

    #[test]
    fn a_declined_card_fails_payment_and_skips_the_rest() {
        assert_eq!(StepState::of(1, 2, true), StepState::Done);
        assert_eq!(StepState::of(2, 2, true), StepState::Failed);
        assert_eq!(StepState::of(3, 2, true), StepState::Skipped);
        assert_eq!(StepState::of(4, 2, true), StepState::Skipped);
    }
}
