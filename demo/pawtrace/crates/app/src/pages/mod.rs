//! One module per route.

pub mod admin;
pub mod checkout;
pub mod home;
pub mod inspector;
pub mod not_found;
pub mod order;
pub mod product;

use leptos::prelude::*;
use leptos_meta::{Body, Link, Title};

/// Google Fonts for the storefront look.
pub const STORE_FONTS: &str = "https://fonts.googleapis.com/css2?family=Inter:wght@400;500;600;700&family=Space+Grotesk:wght@500;600;700&family=JetBrains+Mono:wght@400;500&display=swap";
/// Google Fonts for the back-office look.
pub const ADMIN_FONTS: &str = "https://fonts.googleapis.com/css2?family=IBM+Plex+Sans:wght@400;500;600;700&family=IBM+Plex+Mono:wght@400;500&display=swap";

/// Sets the page title, the theme class on `<body>` and the theme's fonts.
#[component]
pub fn PageMeta(
    /// Document title.
    title: String,
    /// `theme-store`, `theme-admin` or `theme-console`.
    theme: &'static str,
) -> impl IntoView {
    let fonts = if theme == "theme-admin" {
        ADMIN_FONTS
    } else {
        STORE_FONTS
    };
    view! {
        <Title text=title/>
        <Body {..} class=theme/>
        <Link rel="preconnect" href="https://fonts.googleapis.com"/>
        <Link rel="stylesheet" href=fonts/>
    }
}
