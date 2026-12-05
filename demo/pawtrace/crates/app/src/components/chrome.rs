//! Storefront chrome: the triad-rs strip, the store header with its cart badge, the footer.

use leptos::prelude::*;

use super::icons::{CartIcon, PawLogo, SearchIcon};
use crate::app::CartState;
use crate::mock::FEATURED_SKU;

/// The dark strip above the store header.
#[component]
pub fn TopBar() -> impl IntoView {
    view! {
        <div class="topbar">
            <div class="topbar-in">
                <span class="topbar-brand">
                    <span class="mono">"triad-rs"</span>
                    <span>"Demo store · event-sourced · CQRS · DDD · Rust end to end"</span>
                </span>
                <a class="topbar-link" href="/inspector">"Open the inspector"</a>
            </div>
        </div>
    }
}

/// The Pawtrace wordmark linking home.
#[component]
pub fn Logo() -> impl IntoView {
    view! {
        <a class="logo" href="/">
            <PawLogo/>
            <span class="logo-word">"Pawtrace"</span>
        </a>
    }
}

/// The five pet categories in the header. Like the design, each links to the product page.
#[component]
pub fn PetNav(
    /// Use the animated underline (home page).
    #[prop(optional)]
    underline: bool,
    /// Category marked `aria-current="page"`.
    #[prop(optional)]
    current: Option<&'static str>,
) -> impl IntoView {
    let href = format!("/product/{FEATURED_SKU}");
    let class = if underline { "nav-a" } else { "" };
    view! {
        <nav class="store-nav" aria-label="Shop by pet">
            {["Dogs", "Cats", "Fish", "Birds", "Small pets"]
                .into_iter()
                .map(|name| {
                    let aria = (current == Some(name)).then_some("page");
                    view! { <a class=class href=href.clone() aria-current=aria>{name}</a> }
                })
                .collect_view()}
        </nav>
    }
}

/// The cart button with its item badge. `bump` is the badge's animation class.
#[component]
pub fn CartButton(
    /// Class on the badge (`bump`, `bump-a`, `bump-b` or empty).
    #[prop(into)]
    bump: Signal<&'static str>,
) -> impl IntoView {
    let cart = expect_context::<CartState>();
    view! {
        <a class="btn btn-dark cart-btn" href="/checkout" aria-label=move || format!("Cart, {} items", cart.count.get())>
            <CartIcon/>
            <span class=move || format!("cart-badge {}", bump.get())>{move || cart.count.get()}</span>
        </a>
    }
}

/// The storefront search box.
#[component]
pub fn SearchBox() -> impl IntoView {
    view! {
        <label class="search">
            <SearchIcon/>
            <span class="sr-only">"Search products"</span>
            <input type="search" placeholder="Search 4,200 products"/>
        </label>
    }
}

/// The footer on the home page.
#[component]
pub fn StoreFooter() -> impl IntoView {
    view! {
        <footer class="store-footer">
            <span>"Pawtrace is a demo store. No real orders are placed or charged."</span>
            <span class="store-footer-links">
                <a href="/admin">"Store admin"</a>
                <a href="/inspector">"Inspector"</a>
                <a href="/orders/10482">"Sample order"</a>
                <a href="https://github.com/">"Source on GitHub"</a>
            </span>
        </footer>
    }
}
