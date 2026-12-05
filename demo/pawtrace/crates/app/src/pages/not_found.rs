//! Fallback for unknown routes.

use leptos::prelude::*;

use super::PageMeta;
use crate::components::chrome::{Logo, TopBar};

/// 404 page in the storefront look.
#[component]
pub fn NotFound() -> impl IntoView {
    #[cfg(feature = "ssr")]
    if let Some(res) = use_context::<leptos_axum::ResponseOptions>() {
        res.set_status(axum::http::StatusCode::NOT_FOUND);
    }
    view! {
        <PageMeta title="Pawtrace — Not found".into() theme="theme-store"/>
        <div class="store-page">
            <TopBar/>
            <header class="store-header"><div class="store-header-in"><Logo/></div></header>
            <main style="max-width: 1280px; margin: 0 auto; padding: 64px 24px; display: flex; flex-direction: column; gap: 16px">
                <h1 class="display" style="margin: 0; font-size: 44px; letter-spacing: -0.03em">"Nothing on the record here"</h1>
                <p style="margin: 0; font-size: 17px; color: #4A505C">"That page isn't part of the demo. "<a href="/">"Back to the store"</a></p>
            </main>
        </div>
    }
}
