//! Storefront home (`Main.dc.html`).

use leptos::prelude::*;

use super::PageMeta;
use crate::components::chrome::{CartButton, Logo, PetNav, SearchBox, StoreFooter, TopBar};
use crate::components::icons::{Icon, path};
use crate::components::inspector::{InspectorBar, InspectorDrawer};
use crate::mock::{self, FEATURED_SKU};

/// `/`: hero, categories, best sellers, the four pillars and the drawer.
#[component]
pub fn HomePage() -> impl IntoView {
    let insp = RwSignal::new(false);
    let product_href = format!("/product/{FEATURED_SKU}");

    view! {
        <PageMeta title="Pawtrace — Home".into() theme="theme-store"/>
        <div class="store-page page-home">
            <TopBar/>
            <header class="store-header">
                <div class="store-header-in">
                    <Logo/>
                    <PetNav underline=true/>
                    <div class="header-tools">
                        <SearchBox/>
                        <CartButton bump=Signal::stored("bump")/>
                    </div>
                </div>
            </header>

            <Hero product_href=product_href.clone()/>
            <Categories product_href=product_href.clone()/>
            <BestSellers product_href=product_href.clone()/>
            <Pillars/>
            <StoreFooter/>

            <InspectorDrawer open=insp ms="0.6 ms">
                <InspectorBar slot>
                    <span class="insp-kind">"QUERY"</span>
                    <span class="insp-name">"catalog::BestSellers"</span>
                </InspectorBar>
                <HomeUnderTheHood product_href/>
            </InspectorDrawer>
        </div>
    }
}

#[component]
fn Hero(product_href: String) -> impl IntoView {
    view! {
        <section style="max-width: 1280px; margin: 0 auto; padding: 64px 24px 48px; display: flex; flex-wrap: wrap; gap: 48px; align-items: stretch">
            <div style="flex: 999 1 520px; min-width: 0; display: flex; flex-direction: column; justify-content: center; gap: 28px">
                <h1 class="display" style="margin: 0; font-weight: 700; font-size: 68px; line-height: 1.02; letter-spacing: -0.035em; text-wrap: balance">
                    <span class="h-line">"Everything your pet needs."</span>
                    <span class="h-line" style="color: #C2410C">"Every change on the record."</span>
                </h1>
                <p class="rise d1" style="margin: 0; font-size: 19px; line-height: 1.6; color: #4A505C; max-width: 34em">
                    "Pawtrace is a full petstore running on triad-rs. Carts, stock, payments and shipping are aggregates in their own bounded contexts, and every page you browse is served from a read model built from the event log."
                </p>
                <div class="rise d2" style="display: flex; flex-wrap: wrap; gap: 12px">
                    <a class="btn btn-primary" href=product_href style="display: inline-flex; align-items: center; gap: 10px; height: 52px; padding: 0 24px; border-radius: 12px; background: #C2410C; color: #FFFFFF; text-decoration: none; font-weight: 600; font-size: 16px">
                        "Shop best sellers"
                        <Icon d=path::ARROW/>
                    </a>
                    <a class="btn btn-ghost" href="/inspector" style="display: inline-flex; align-items: center; height: 52px; padding: 0 24px; border-radius: 12px; background: #FFFFFF; border: 1px solid #D5D8DE; color: #14161A; text-decoration: none; font-weight: 600; font-size: 16px">
                        "See how it's built"
                    </a>
                </div>
            </div>
            <div style="flex: 1 1 380px; min-width: 0; min-height: 440px; display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); grid-template-rows: repeat(2, minmax(0, 1fr)); gap: 12px">
                <div class="tile" style="grid-row: span 2; border-radius: 24px; background: #FDE7DA; color: #9A3412; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 16px; padding: 20px; position: relative; overflow: hidden">
                    <span class="drift" style="display: block"><Icon d=mock::icon::BONE size=128 width="1"/></span>
                    <span style="position: absolute; left: 14px; bottom: 14px; font-size: 12px; background: #FFFFFF; padding: 5px 9px; border-radius: 6px">"[HERO PHOTO]"</span>
                </div>
                <div class="tile" style="border-radius: 24px; background: #E3ECF7; color: #1E4E8C; display: flex; align-items: center; justify-content: center">
                    <span class="drift" style="display: block; animation-delay: -2s"><Icon d=mock::icon::YARN size=64 width="1.2"/></span>
                </div>
                <div class="tile" style="border-radius: 24px; background: #14161A; color: #FFFFFF; padding: 22px; display: flex; flex-direction: column; justify-content: flex-end; gap: 6px">
                    <span class="display" style="font-weight: 600; font-size: 23px; line-height: 1.15">"Free delivery over $75"</span>
                    <span style="font-size: 14px; line-height: 1.5; color: #C9CDD4">"Most orders arrive in 2 days across BC and Alberta."</span>
                </div>
            </div>
        </section>
    }
}

#[component]
fn Categories(product_href: String) -> impl IntoView {
    view! {
        <section aria-labelledby="cats-h" style="max-width: 1280px; margin: 0 auto; padding: 24px 24px 48px; display: flex; flex-direction: column; gap: 20px">
            <h2 id="cats-h" class="display" style="margin: 0; font-size: 30px; font-weight: 600; letter-spacing: -0.02em">"Shop by pet"</h2>
            <div style="display: grid; grid-template-columns: repeat(auto-fill, minmax(200px, 1fr)); gap: 16px">
                <For each=mock::catalog_view key=|c| c.name let:c>
                    <a class="lift inview" href=product_href.clone() style="display: block; text-decoration: none; color: #14161A; border-radius: 18px">
                        <span class="lift-s" style="display: flex; flex-direction: column; gap: 14px; padding: 20px; border-radius: 18px; background: #FFFFFF; border: 1px solid #E3E5EA">
                            <span class="lift-i" style=format!("width: 56px; height: 56px; border-radius: 16px; background: {}; display: flex; align-items: center; justify-content: center; color: {}", c.tint.0, c.tint.1)>
                                <Icon d=c.icon size=28 width="1.8"/>
                            </span>
                            <span style="display: flex; flex-direction: column; gap: 2px">
                                <span style="font-weight: 600; font-size: 17px">{c.name}</span>
                                <span class="tnum" style="font-size: 14px; color: #5B6170">{c.count}" products"</span>
                            </span>
                        </span>
                    </a>
                </For>
            </div>
        </section>
    }
}

#[component]
fn BestSellers(product_href: String) -> impl IntoView {
    view! {
        <section aria-labelledby="feat-h" style="max-width: 1280px; margin: 0 auto; padding: 16px 24px 64px; display: flex; flex-direction: column; gap: 20px">
            <div style="display: flex; flex-wrap: wrap; gap: 12px; align-items: baseline; justify-content: space-between">
                <h2 id="feat-h" class="display" style="margin: 0; font-size: 30px; font-weight: 600; letter-spacing: -0.02em">"Best sellers this week"</h2>
                <span style="font-size: 14px; color: #5B6170">"Ranked live from every order placed"</span>
            </div>
            <div style="display: grid; grid-template-columns: repeat(auto-fill, minmax(260px, 1fr)); gap: 20px">
                <For each=mock::best_sellers_view key=|p| p.name let:p>
                    <article class="lift inview" style="display: flex; flex-direction: column">
                        <div class="lift-s" style="flex: 1; display: flex; flex-direction: column; background: #FFFFFF; border: 1px solid #E3E5EA; border-radius: 20px; overflow: hidden">
                            <a href=product_href.clone() aria-label=p.name style=format!("height: 210px; background: {}; display: flex; align-items: center; justify-content: center; color: {}", p.tint.0, p.tint.1)>
                                <span class="lift-i" style="display: block"><Icon d=p.icon size=88 width="1.2"/></span>
                            </a>
                            <div style="padding: 18px; display: flex; flex-direction: column; gap: 10px; flex: 1">
                                <span style="font-size: 13px; color: #5B6170; font-weight: 500">{p.category}</span>
                                <a href=product_href.clone() style="color: #14161A; text-decoration: none; font-weight: 600; font-size: 17px; line-height: 1.3">{p.name}</a>
                                <span style=format!("display: flex; gap: 8px; align-items: center; font-size: 13px; color: {}", p.level.ink())>
                                    <span class="dot" style="width: 8px; height: 8px; border-radius: 4px"></span>
                                    {p.stock}
                                </span>
                                <div style="margin-top: auto; display: flex; justify-content: space-between; align-items: center; gap: 12px; padding-top: 6px">
                                    <span class="display tnum" style="font-weight: 600; font-size: 22px">{p.price}</span>
                                    <a class="btn btn-dark" href="/checkout" style="display: inline-flex; align-items: center; height: 44px; padding: 0 16px; border-radius: 10px; background: #14161A; color: #FFFFFF; text-decoration: none; font-weight: 600; font-size: 14px">"Add to cart"</a>
                                </div>
                            </div>
                        </div>
                    </article>
                </For>
            </div>
        </section>
    }
}

#[component]
fn Pillars() -> impl IntoView {
    view! {
        <section aria-labelledby="why-h" style="background: #FFFFFF; border-top: 1px solid #E3E5EA; border-bottom: 1px solid #E3E5EA">
            <div style="max-width: 1280px; margin: 0 auto; padding: 72px 24px; display: flex; flex-wrap: wrap; gap: 48px; align-items: flex-start">
                <div style="flex: 1 1 320px; min-width: 0; display: flex; flex-direction: column; gap: 16px">
                    <h2 id="why-h" class="display" style="margin: 0; font-size: 44px; font-weight: 600; letter-spacing: -0.03em; line-height: 1.05; text-wrap: balance">
                        "A real store, built the way triad-rs wants you to build one"
                    </h2>
                    <p style="margin: 0; font-size: 17px; line-height: 1.6; color: #4A505C">"Four ideas carry the whole demo. Each one is visible somewhere you can click."</p>
                    <a class="btn btn-ghost" href="/inspector" style="align-self: flex-start; display: inline-flex; align-items: center; height: 48px; padding: 0 20px; border-radius: 12px; border: 1px solid #D5D8DE; background: #FFFFFF; color: #14161A; text-decoration: none; font-weight: 600; font-size: 15px">
                        "Open the inspector"
                    </a>
                </div>
                <dl style="flex: 2 1 560px; min-width: 0; margin: 0; display: flex; flex-direction: column">
                    <For each=mock::pillars key=|f| f.title let:f>
                        <div class="inview" style="display: flex; flex-wrap: wrap; gap: 12px 32px; padding: 28px 0; border-top: 1px solid #E3E5EA">
                            <dt style="flex: 1 1 220px; display: flex; flex-direction: column; gap: 8px">
                                <span class="display" style="font-weight: 600; font-size: 24px; letter-spacing: -0.01em">{f.title}</span>
                                <span class="mono" style="font-size: 13px; color: #9A3412">{f.metric}</span>
                            </dt>
                            <dd style="flex: 2 1 300px; margin: 0; font-size: 16px; line-height: 1.65; color: #4A505C">
                                {f.body}" "<a href=f.href>{f.cta}</a>
                            </dd>
                        </div>
                    </For>
                </dl>
            </div>
        </section>
    }
}

#[component]
fn HomeUnderTheHood(product_href: String) -> impl IntoView {
    let links = [
        (product_href, "Add to cart fires a command", "AddItemToCart"),
        (
            "/checkout".to_string(),
            "Checkout runs a saga across contexts",
            "CheckoutSaga",
        ),
        (
            "/orders/10482".to_string(),
            "Replay the order to any version",
            "fold(events)",
        ),
        (
            "/admin".to_string(),
            "The same events post the ledger",
            "GeneralLedgerView",
        ),
    ];
    view! {
        <section aria-labelledby="mi-h" style="display: flex; flex-direction: column; gap: 20px">
            <div style="display: flex; flex-wrap: wrap; gap: 12px; justify-content: space-between; align-items: baseline">
                <h2 id="mi-h" class="insp-h2" style="font-size: 26px">"This page, under the hood"</h2>
                <a class="insp-full" href="/inspector">"Full inspector"</a>
            </div>
            <div style="display: flex; flex-wrap: wrap; gap: 20px">
                <div class="d-card">
                    <div class="d-card-head">
                        <h3>"How this page is read"</h3>
                        <span class="tag tag-query">"Query"</span>
                    </div>
                    <code class="mono" style="font-size: 14px">"catalog::BestSellers {}"</code>
                    <p>"Best sellers come from BestSellersView, a projection that re-ranks products every time an OrderPlaced event lands. Category counts come from CatalogView. Nothing on this page touches the write side."</p>
                    <span class="d-meta">"BestSellersView @ pos 1,284,551 · cache hot · "<span class="d-fast">"0.6 ms"</span></span>
                </div>
                <div style="flex: 1 1 340px; min-width: 0; display: flex; flex-direction: column; gap: 10px">
                    <h3 style="margin: 0; font-size: 18px; font-weight: 600">"Follow one order through the system"</h3>
                    {links
                        .into_iter()
                        .map(|(href, text, code)| view! {
                            <a class="insp-link" href=href><span>{text}</span><span class="mono">{code}</span></a>
                        })
                        .collect_view()}
                </div>
            </div>
        </section>
    }
}
