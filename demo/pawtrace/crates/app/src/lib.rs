//! Pawtrace, the triad-rs petstore demo: a Leptos app rendered on the server and hydrated in
//! the browser.
//!
//! This is the **mock frontend** stage. Every page reads from [`mock`], which is shaped like the
//! read models named in `PORT_PLAN.md`, and the live feeds are simulated in the browser. The
//! next stage replaces [`mock`] with server functions over triad-rs projections.

// Leptos views are deeply nested types; the release wasm build needs a higher limit.
#![recursion_limit = "256"]

pub mod app;
pub mod components;
pub mod mock;
pub mod pages;
pub mod util;

/// Browser entry point: hydrates the server-rendered page.
#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    console_error_panic_hook::set_once();
    leptos::mount::hydrate_body(app::App);
}
