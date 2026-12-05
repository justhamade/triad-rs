//! Inline SVG icons from the design. All are decorative (`aria-hidden`) unless noted.

use leptos::prelude::*;

/// The Pawtrace paw mark.
#[component]
pub fn PawLogo(
    /// Pixel size.
    #[prop(default = 30)]
    size: u32,
    /// Stroke colour.
    #[prop(default = "#C2410C")]
    stroke: &'static str,
) -> impl IntoView {
    view! {
        <svg aria-hidden="true" width=size height=size viewBox="0 0 24 24" fill="none" stroke=stroke stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="5.5" cy="10" r="2"></circle>
            <circle cx="9.5" cy="5.5" r="2"></circle>
            <circle cx="14.5" cy="5.5" r="2"></circle>
            <circle cx="18.5" cy="10" r="2"></circle>
            <path d="M12 12c-3 0-6 3.5-6 6a2.5 2.5 0 0 0 3.5 2.3c.9-.4 1.6-.6 2.5-.6s1.6.2 2.5.6A2.5 2.5 0 0 0 18 18c0-2.5-3-6-6-6z"></path>
        </svg>
    }
}

/// A stroked 24×24 icon from one path.
#[component]
pub fn Icon(
    /// Path data.
    d: &'static str,
    /// Pixel size.
    #[prop(default = 18)]
    size: u32,
    /// Stroke width.
    #[prop(default = "2")]
    width: &'static str,
    /// Stroke colour.
    #[prop(default = "currentColor")]
    stroke: &'static str,
    /// Extra class (for animations such as `arrow` or `insp-chev`).
    #[prop(optional)]
    class: &'static str,
) -> impl IntoView {
    view! {
        <svg class=class aria-hidden="true" width=size height=size viewBox="0 0 24 24" fill="none" stroke=stroke stroke-width=width stroke-linecap="round" stroke-linejoin="round">
            <path d=d></path>
        </svg>
    }
}

/// Path data for the icons used across pages.
pub mod path {
    /// Shopping cart wheels and basket.
    pub const CART: &str = "M2 3h3l2.7 12.4a1.5 1.5 0 0 0 1.5 1.1h8.6a1.5 1.5 0 0 0 1.5-1.1L21 7H6";
    /// Arrow right.
    pub const ARROW: &str = "M5 12h14M13 6l6 6-6 6";
    /// Stacked layers (the inspector mark).
    pub const LAYERS: &str = "M12 2 2 7l10 5 10-5-10-5zM2 17l10 5 10-5M2 12l10 5 10-5";
    /// Chevron up.
    pub const CHEVRON_UP: &str = "M6 15l6-6 6 6";
    /// Check mark.
    pub const CHECK: &str = "M5 12l5 5L20 7";
    /// Spinner arc.
    pub const SPIN: &str = "M21 12a9 9 0 1 1-9-9";
    /// Close cross.
    pub const X: &str = "M18 6 6 18M6 6l12 12";
    /// Download.
    pub const DOWNLOAD: &str = "M12 3v12M7 10l5 5 5-5M5 21h14";
    /// Bell.
    pub const BELL: &str = "M6 8a6 6 0 0 1 12 0c0 7 3 9 3 9H3s3-2 3-9M10.3 21a1.9 1.9 0 0 0 3.4 0";
    /// Help (question mark, drawn without the circle).
    pub const HELP: &str = "M9.5 9a2.5 2.5 0 0 1 4.9.7c0 1.7-2.4 2.3-2.4 3.8M12 17h.01";
}

/// The magnifier used in search boxes.
#[component]
pub fn SearchIcon(
    /// Pixel size.
    #[prop(default = 18)]
    size: u32,
    /// Stroke colour.
    #[prop(default = "#5B6170")]
    stroke: &'static str,
) -> impl IntoView {
    view! {
        <svg aria-hidden="true" width=size height=size viewBox="0 0 24 24" fill="none" stroke=stroke stroke-width="2" stroke-linecap="round">
            <circle cx="11" cy="11" r="7"></circle>
            <path d="m20 20-4-4"></path>
        </svg>
    }
}

/// The cart icon (wheels plus basket).
#[component]
pub fn CartIcon() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">
            <circle cx="9" cy="20" r="1.5"></circle>
            <circle cx="18" cy="20" r="1.5"></circle>
            <path d=path::CART></path>
        </svg>
    }
}

/// A filled play triangle.
#[component]
pub fn PlayIcon() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="currentColor"><path d="M7 4v16l13-8z"></path></svg>
    }
}

/// Filled pause bars.
#[component]
pub fn PauseIcon() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="14" height="14" viewBox="0 0 24 24" fill="currentColor"><path d="M6 4h4v16H6zM14 4h4v16h-4z"></path></svg>
    }
}
