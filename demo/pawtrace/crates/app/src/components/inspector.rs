//! The DDD Event Inspector drawer: one component on every page except the full inspector.
//! Collapsed by default and sticky at the bottom; it expands upward. Each page passes its own
//! bar summary (an [`InspectorBar`] slot) and its own panel content (children).

use leptos::prelude::*;

use super::icons::{Icon, path};

/// The page-specific part of the collapsed bar, between the title and the timing.
#[slot]
pub struct InspectorBar {
    children: ChildrenFn,
}

/// The drawer. `open` is owned by the page so it can react to opening (Checkout starts the
/// saga, Product clears its unread count).
#[component]
pub fn InspectorDrawer(
    /// Whether the drawer is open.
    open: RwSignal<bool>,
    /// The timing shown on the right of the bar.
    #[prop(into)]
    ms: Signal<String>,
    /// Called with the new state after every toggle.
    #[prop(optional, into)]
    on_toggle: Option<Callback<bool>>,
    /// Bar summary.
    inspector_bar: InspectorBar,
    /// Panel content.
    children: Children,
) -> impl IntoView {
    let toggle = move |_| {
        let next = !open.get_untracked();
        open.set(next);
        if let Some(cb) = on_toggle {
            cb.run(next);
        }
    };
    view! {
        <div class="insp" class=("insp-open", move || open.get())>
            <div class="insp-body" id="insp-panel" role="region" aria-label="DDD Event Inspector">
                <div>
                    <div class="insp-scroll">
                        <div class="insp-content">{children()}</div>
                    </div>
                </div>
            </div>
            <button
                type="button"
                class="insp-toggle"
                on:click=toggle
                aria-expanded=move || open.get().to_string()
                aria-controls="insp-panel"
            >
                <span class="insp-bar">
                    <span class="insp-title">
                        <Icon d=path::LAYERS width="1.8" stroke="#FB923C"/>
                        "DDD Event Inspector"
                    </span>
                    {(inspector_bar.children)()}
                    <span class="insp-right">
                        <span class="insp-ms">{ms}</span>
                        <span class="insp-hint">{move || if open.get() { "Hide" } else { "Show" }}</span>
                        <Icon d=path::CHEVRON_UP size=16 stroke="#FDBA74" class="insp-chev"/>
                    </span>
                </span>
            </button>
        </div>
    }
}
