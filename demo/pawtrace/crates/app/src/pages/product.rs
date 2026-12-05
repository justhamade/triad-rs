//! Product detail (`Product.dc.html`). Add to cart is the signature moment: the stock figures
//! tick, the cart badge bumps, a `StockReserved` row slides into the stream, a toast appears and
//! the inspector bar counts the unread events.

use leptos::prelude::*;
use leptos_router::hooks::use_params_map;
use leptos_use_timeout_fn::use_timeout_fn;

use super::{PageMeta, not_found::NotFound};
use crate::app::CartState;
use crate::components::chrome::{CartButton, Logo, PetNav, TopBar};
use crate::components::icons::{Icon, path};
use crate::components::inspector::{InspectorBar, InspectorDrawer};
use crate::mock::{self, ProductDetail, StockEvent, StockLevel};
use crate::util::{flip_class, money};

/// How long the "Added" toast stays up.
const TOAST_MS: f64 = 4200.0;
/// The event stream table shows this many rows.
const STREAM_ROWS: usize = 7;
/// The largest quantity the stepper allows.
const MAX_QTY: i32 = 9;

/// `/product/:sku`.
#[component]
pub fn ProductPage() -> impl IntoView {
    let params = use_params_map();
    let detail = move || {
        params
            .read()
            .get("sku")
            .and_then(|sku| mock::product_detail_view(&sku))
    };
    view! {
        {move || match detail() {
            Some(product) => view! { <ProductView product/> }.into_any(),
            None => view! { <NotFound/> }.into_any(),
        }}
    }
}

/// One of my own `StockReserved` events, added by Add to cart.
#[derive(Clone, Debug, PartialEq)]
struct MyReservation {
    version: u32,
    qty: i32,
    available_after: i32,
}

#[component]
fn ProductView(product: ProductDetail) -> impl IntoView {
    let cart = expect_context::<CartState>();
    let ProductDetail {
        sku,
        eyebrow,
        name,
        pitch,
        sizes,
        default_size,
        photos,
        on_hand,
        reserved: reserved0,
        life_stage,
    } = product;
    let available0 = on_hand - reserved0;

    // Page state (the design's `this.state`).
    let size = RwSignal::new(default_size);
    let qty = RwSignal::new(1_i32);
    let img = RwSignal::new(0_usize);
    let img_flip = RwSignal::new(false);
    let added = RwSignal::new(0_i32);
    let adds = RwSignal::new(0_u32);
    let last_qty = RwSignal::new(0_i32);
    let toast = RwSignal::new(false);
    let flip = RwSignal::new(false);
    let price_flip = RwSignal::new(false);
    let mine = RwSignal::new(Vec::<MyReservation>::new());
    let insp = RwSignal::new(false);
    let seen = RwSignal::new(0_u32);

    let hide_toast = use_timeout_fn(move |_: ()| toast.set(false), TOAST_MS);

    // Derived values (the design's `renderVals()`).
    let sizes = StoredValue::new(sizes);
    let photos = StoredValue::new(photos);
    let current = Memo::new(move |_| sizes.with_value(|s| s[size.get()]));
    let available = Memo::new(move |_| available0 - added.get());
    let reserved = Memo::new(move |_| reserved0 + added.get());
    let too_many = Memo::new(move |_| qty.get() > available.get());
    let sold_out = Memo::new(move |_| available.get() <= 0);
    let level = Memo::new(move |_| StockLevel::for_available(available.get()));
    let just_added = Memo::new(move |_| adds.get() > 0);
    let tick_class = move || {
        if just_added.get() {
            flip_class(flip.get(), "tick-a", "tick-b")
        } else {
            ""
        }
    };

    let add = {
        let start = hide_toast.start.clone();
        let stop = hide_toast.stop.clone();
        move |_| {
            let q = qty.get_untracked();
            if q > available.get_untracked() {
                return;
            }
            let row = MyReservation {
                version: 320 + adds.get_untracked(),
                qty: q,
                available_after: available.get_untracked() - q,
            };
            mine.update(|m| m.insert(0, row));
            added.update(|a| *a += q);
            adds.update(|n| *n += 1);
            last_qty.set(q);
            toast.set(true);
            flip.update(|f| *f = !*f);
            cart.count.update(|c| *c += q.unsigned_abs());
            stop();
            start(());
        }
    };

    // The inspector's stream: my reservations on top of the stored tail.
    let events = Memo::new(move |_| {
        let mut rows: Vec<StockEvent> = mine
            .get()
            .iter()
            .map(|m| StockEvent {
                version: m.version,
                name: "StockReserved",
                data: format!("{{ qty: {}, cart: \"cart-7f3a\" }}", m.qty),
                available_after: m.available_after,
                at: "just now",
                color: "#FB923C",
            })
            .collect();
        rows.extend(mock::inventory_stream_tail());
        rows.truncate(STREAM_ROWS);
        rows
    });
    let newest_mine = Memo::new(move |_| mine.with(|m| m.first().map(|r| r.version)));

    let on_toggle = Callback::new(move |_open: bool| seen.set(adds.get_untracked()));
    let new_events = move || !insp.get() && adds.get() > seen.get();

    let photo = move |i: usize| photos.with_value(|p| p[i]);

    view! {
        <PageMeta title="Pawtrace — Product detail".into() theme="theme-store"/>
        <div class="store-page page-product">
            <TopBar/>
            <header class="store-header">
                <div class="store-header-in">
                    <Logo/>
                    <PetNav current="Dogs"/>
                    <div class="header-tools">
                        <CartButton bump=Signal::derive(move || if just_added.get() { flip_class(flip.get(), "bump-a", "bump-b") } else { "" })/>
                    </div>
                </div>
            </header>

            <main style="max-width: 1280px; margin: 0 auto; padding: 24px 24px 56px; display: flex; flex-direction: column; gap: 40px">
                <nav aria-label="Breadcrumb" style="font-size: 14px; color: #5B6170; display: flex; gap: 8px; flex-wrap: wrap">
                    <a href="/">"Home"</a><span aria-hidden="true">"/"</span>
                    <a href="/">"Dogs"</a><span aria-hidden="true">"/"</span>
                    <a href="/">"Food"</a><span aria-hidden="true">"/"</span>
                    <span>{name}</span>
                </nav>

                <div style="display: flex; flex-wrap: wrap; gap: 48px; align-items: flex-start">
                    // Gallery
                    <div style="flex: 1 1 480px; min-width: 0; display: flex; flex-direction: column; gap: 14px">
                        <div class="stage" style=move || { let (bg, ink, _) = photo(img.get()); format!("aspect-ratio: 1 / 1; max-height: 560px; border-radius: 28px; background: {bg}; display: flex; align-items: center; justify-content: center; color: {ink}; position: relative; overflow: hidden") }>
                            <span class=move || flip_class(img_flip.get(), "pop-a", "pop-b") style="display: block">
                                <svg role="img" aria-label="Product photo placeholder" width="200" height="200" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="0.9" stroke-linecap="round" stroke-linejoin="round">
                                    <path d=move || photo(img.get()).2></path>
                                </svg>
                            </span>
                            <span class="ph-label" style="left: 16px; bottom: 16px">"[PRODUCT PHOTO "{move || img.get() + 1}" of 4]"</span>
                        </div>
                        <div style="display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 12px">
                            {(0..photos.with_value(Vec::len))
                                .map(|i| {
                                    let (bg, _, _) = photo(i);
                                    view! {
                                        <button
                                            type="button"
                                            class="thumb"
                                            class:on=move || img.get() == i
                                            on:click=move |_| if img.get_untracked() != i { img.set(i); img_flip.update(|f| *f = !*f); }
                                            aria-label=format!("Show photo {}", i + 1)
                                            aria-pressed=move || (img.get() == i).to_string()
                                            style=format!("background: {bg}")
                                        ></button>
                                    }
                                })
                                .collect_view()}
                        </div>
                    </div>

                    // Buy box
                    <div style="flex: 1 1 440px; min-width: 0; display: flex; flex-direction: column; gap: 24px">
                        <div class="rise" style="display: flex; flex-direction: column; gap: 12px">
                            <span style="font-size: 14px; color: #5B6170; font-weight: 500">{eyebrow}</span>
                            <h1 class="display" style="margin: 0; font-weight: 700; font-size: 48px; line-height: 1.04; letter-spacing: -0.03em">{name}</h1>
                            <p style="margin: 0; font-size: 17px; line-height: 1.6; color: #4A505C; max-width: 34em">{pitch}</p>
                        </div>

                        <div class="rise d1" style="display: flex; align-items: baseline; gap: 12px; flex-wrap: wrap">
                            <span class="display tnum" style="font-weight: 600; font-size: 38px">
                                <span class=move || flip_class(price_flip.get(), "tick-a", "tick-b")>{move || money(current.get().price)}</span>
                            </span>
                            <span style="font-size: 13px; color: #5B6170">"Price last changed 3 days ago"</span>
                        </div>

                        <fieldset class="rise d1" style="border: 0; margin: 0; padding: 0; display: flex; flex-direction: column; gap: 10px">
                            <legend style="font-weight: 600; font-size: 15px; margin-bottom: 10px; padding: 0">"Bag size"</legend>
                            <div style="display: flex; gap: 10px; flex-wrap: wrap">
                                {sizes.with_value(|s| s.iter().enumerate().map(|(i, o)| {
                                    let label = o.label;
                                    view! {
                                        <button
                                            type="button"
                                            class="pill size-pill"
                                            class:on=move || size.get() == i
                                            aria-pressed=move || (size.get() == i).to_string()
                                            on:click=move |_| { size.set(i); price_flip.update(|f| *f = !*f); }
                                        >{label}</button>
                                    }
                                }).collect_view())}
                            </div>
                        </fieldset>

                        <div class="rise d2" style="display: flex; gap: 12px; flex-wrap: wrap; align-items: center">
                            <div style="display: flex; align-items: center; border: 1px solid #D5D8DE; border-radius: 12px; background: #FFFFFF; height: 52px">
                                <button type="button" class="btn btn-soft" aria-label="Decrease quantity" on:click=move |_| qty.update(|q| *q = (*q - 1).max(1)) style="width: 48px; height: 50px; border: 0; border-radius: 11px 0 0 11px; background: #FFFFFF; font-size: 22px; cursor: pointer; color: #14161A">"−"</button>
                                <span aria-live="polite" class="tnum" style="min-width: 32px; text-align: center; font-weight: 600; font-size: 17px">{qty}</span>
                                <button type="button" class="btn btn-soft" aria-label="Increase quantity" on:click=move |_| qty.update(|q| *q = (*q + 1).min(MAX_QTY)) style="width: 48px; height: 50px; border: 0; border-radius: 0 11px 11px 0; background: #FFFFFF; font-size: 22px; cursor: pointer; color: #14161A">"+"</button>
                            </div>
                            <button
                                type="button"
                                class="btn btn-primary add-btn"
                                on:click=add
                                disabled=move || sold_out.get() || too_many.get()
                                style="flex: 1 1 200px; display: inline-flex; align-items: center; justify-content: center; gap: 10px; height: 52px; padding: 0 24px; border: 0; border-radius: 12px; color: #FFFFFF; font: inherit; font-weight: 600; font-size: 16px; cursor: pointer"
                            >
                                {move || if sold_out.get() { "Out of stock".to_string() } else { format!("Add to cart · {}", money(current.get().price * f64::from(qty.get()))) }}
                            </button>
                        </div>
                        <Show when=move || too_many.get() && !sold_out.get()>
                            <span role="alert" style="font-size: 14px; color: #B42318; margin-top: -12px">
                                "Only "{move || available.get().max(0)}" left. Lower the quantity to add this to your cart."
                            </span>
                        </Show>

                        <div class="rise d2" style="background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 18px; padding: 20px; display: flex; flex-direction: column; gap: 14px; box-shadow: 0 1px 2px rgba(20,22,26,.04)">
                            <div style="display: flex; justify-content: space-between; align-items: center; gap: 12px; flex-wrap: wrap">
                                <span class=move || level.get().class() style="display: flex; gap: 8px; align-items: center; font-weight: 600; font-size: 15px">
                                    <span class="dot" style="width: 10px; height: 10px; border-radius: 5px"></span>
                                    {move || if available.get() > 0 { format!("{} available to ship today", available.get()) } else { "Out of stock — back soon".to_string() }}
                                </span>
                                <span style="font-size: 12px; color: #5B6170">"Updates for every shopper as carts change"</span>
                            </div>
                            <div style="display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 10px">
                                <StockFigure label="On hand"><span>{on_hand}</span></StockFigure>
                                <StockFigure label="Reserved in carts"><span class=tick_class>{reserved}</span></StockFigure>
                                <StockFigure label="Available">
                                    <span class=move || level.get().class()><span class=tick_class>{move || available.get().max(0)}</span></span>
                                </StockFigure>
                            </div>
                            <span style="font-size: 13px; color: #5B6170">"Free delivery over $75 · Arrives Tue, Dec 8 in Vancouver"</span>
                        </div>
                    </div>
                </div>

                <section aria-labelledby="det-h" style="display: flex; flex-wrap: wrap; gap: 24px">
                    <div style="flex: 2 1 420px; min-width: 0; background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 20px; padding: 26px; display: flex; flex-direction: column; gap: 12px">
                        <h2 id="det-h" class="display" style="margin: 0; font-size: 24px; font-weight: 600">"About this food"</h2>
                        <p style="margin: 0; font-size: 15px; line-height: 1.65; color: #4A505C; max-width: 65ch">"[PRODUCT DESCRIPTION — ingredients, feeding guide and sourcing notes from the Catalog context.]"</p>
                    </div>
                    <div style="flex: 1 1 280px; min-width: 0; background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 20px; padding: 26px; display: flex; flex-direction: column; gap: 10px; font-size: 14px">
                        <h2 class="display" style="margin: 0; font-size: 24px; font-weight: 600">"Specs"</h2>
                        <div style="display: flex; justify-content: space-between; gap: 12px; border-bottom: 1px solid #EEF0F3; padding: 8px 0"><span style="color: #5B6170">"SKU"</span><span class="mono">{sku}</span></div>
                        <div style="display: flex; justify-content: space-between; gap: 12px; border-bottom: 1px solid #EEF0F3; padding: 8px 0"><span style="color: #5B6170">"Life stage"</span><span>{life_stage}</span></div>
                        <div style="display: flex; justify-content: space-between; gap: 12px; padding: 8px 0"><span style="color: #5B6170">"Weight"</span><span>{move || current.get().label}</span></div>
                    </div>
                </section>
            </main>

            <Show when=move || toast.get()>
                <div class="toast" role="status" style="position: fixed; right: 24px; bottom: 72px; z-index: 30; max-width: 380px; background: #14161A; color: #FFFFFF; border-radius: 16px; padding: 16px 18px; display: flex; gap: 14px; align-items: center; box-shadow: 0 24px 48px -16px rgba(20,22,26,.55)">
                    <span style="width: 36px; height: 36px; border-radius: 18px; background: #23683F; display: flex; align-items: center; justify-content: center; flex: none">
                        <Icon d=path::CHECK width="2.4" stroke="#FFFFFF"/>
                    </span>
                    <span style="flex: 1; display: flex; flex-direction: column; gap: 3px">
                        <span style="font-weight: 600; font-size: 15px">"Added "{last_qty}" × "{move || current.get().label}" bag"</span>
                        <span style="font-size: 12px; color: #9AA3AF">"Open the DDD Event Inspector below to see what happened"</span>
                    </span>
                    <a href="/checkout" style="color: #FDBA74; font-weight: 600; font-size: 14px; padding: 10px 4px">"View cart"</a>
                </div>
            </Show>

            <InspectorDrawer open=insp on_toggle ms=Signal::derive(move || if just_added.get() { "1.7 ms".to_string() } else { "0.4 ms".to_string() })>
                <InspectorBar slot>
                    <Show when=new_events>
                        <span class="new-pill insp-new">{move || (adds.get() - seen.get()) * 2}" new"</span>
                    </Show>
                    <span class="insp-kind" class:cmd=just_added>{move || if just_added.get() { "COMMAND" } else { "QUERY" }}</span>
                    <span class="insp-name">{move || if just_added.get() { "ordering::AddItemToCart" } else { "catalog::GetProductDetail" }}</span>
                </InspectorBar>
                <section aria-labelledby="hood-h" style="display: flex; flex-direction: column; gap: 28px">
                    <div style="display: flex; flex-wrap: wrap; gap: 12px; justify-content: space-between; align-items: baseline">
                        <h2 id="hood-h" class="insp-h2" style="font-size: 30px">"This page, under the hood"</h2>
                        <a class="insp-full" href="/inspector">"Full inspector"</a>
                    </div>
                    <div style="display: flex; flex-wrap: wrap; gap: 20px">
                        <div class="d-card">
                            <div class="d-card-head"><h3>"How the page is read"</h3><span class="tag tag-query">"Query"</span></div>
                            <code class="mono" style="font-size: 14px; color: #E6E8EB">{format!("GetProductDetail {{ sku: \"{sku}\" }}")}</code>
                            <p>"One query, one denormalized read model. Price, stock and copy are already joined when the event lands, so the page never fans out to other contexts."</p>
                            <span class="d-meta">"ProductDetailView · InventoryLevels · "<span class="d-fast">"0.4 ms"</span></span>
                        </div>
                        <div class="d-card cmd-card" class:hot=toast>
                            <div class="d-card-head"><h3>"What Add to cart sends"</h3><span class="tag tag-cmd">"Command"</span></div>
                            <code class="mono" style="font-size: 14px; color: #E6E8EB">"AddItemToCart { sku, qty: "{qty}" }"</code>
                            <p>"The Cart aggregate checks its invariants and appends ItemAddedToCart. Inventory reacts with StockReserved, which is why the numbers above move the moment you click."</p>
                            <span class="d-meta">"Cart aggregate → Inventory · "<span class="d-fast">"1.7 ms"</span></span>
                        </div>
                    </div>
                    <div style="display: flex; flex-direction: column; gap: 10px">
                        <h3 style="margin: 0; font-weight: 600; font-size: 16px">"Event stream · inventory-"{sku}</h3>
                        <div class="d-table-box">
                            <table class="d-table" style="min-width: 640px">
                                <thead>
                                    <tr>
                                        <th scope="col">"Version"</th>
                                        <th scope="col">"Event"</th>
                                        <th scope="col">"Payload"</th>
                                        <th scope="col">"Available after"</th>
                                        <th scope="col">"When"</th>
                                    </tr>
                                </thead>
                                <tbody>
                                    <For each=move || events.get() key=|e| e.version let:e>
                                        <tr class=move || if newest_mine.get() == Some(e.version) { flip_class(flip.get(), "row-a", "row-b") } else { "" }>
                                            <td style="color: #9AA3AF">{e.version}</td>
                                            <td style=format!("color: {}", e.color)>{e.name}</td>
                                            <td style="color: #E6E8EB">{e.data.clone()}</td>
                                            <td>{e.available_after}</td>
                                            <td style="color: #9AA3AF">{e.at}</td>
                                        </tr>
                                    </For>
                                </tbody>
                            </table>
                        </div>
                    </div>
                </section>
            </InspectorDrawer>
        </div>
    }
}

/// One of the three small stock figures.
#[component]
fn StockFigure(label: &'static str, children: Children) -> impl IntoView {
    view! {
        <div style="background: #F5F6F8; border-radius: 12px; padding: 12px; display: flex; flex-direction: column; gap: 2px; overflow: hidden">
            <span style="font-size: 12px; color: #5B6170">{label}</span>
            <span class="display tnum" style="font-weight: 600; font-size: 24px">{children()}</span>
        </div>
    }
}
