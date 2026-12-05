//! The HTML shell and the route table.

use leptos::prelude::*;
use leptos_meta::{MetaTags, Stylesheet, provide_meta_context};
use leptos_router::{
    components::{ParentRoute, Route, Router, Routes},
    path,
};

use crate::pages::{
    admin::{
        AdminAnalytics, AdminCustomers, AdminFinance, AdminInventory, AdminOverview, AdminShell,
    },
    checkout::CheckoutPage,
    home::HomePage,
    inspector::InspectorPage,
    not_found::NotFound,
    order::OrderPage,
    product::ProductPage,
};

/// The document around every page. The server renders it; the browser hydrates `<App/>`.
pub fn shell(options: LeptosOptions) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta name="viewport" content="width=device-width, initial-scale=1"/>
                <AutoReload options=options.clone()/>
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body>
                <App/>
            </body>
        </html>
    }
}

/// Cart badge count shared by the store header on every storefront page.
#[derive(Clone, Copy)]
pub struct CartState {
    /// Items in the shopper's cart.
    pub count: RwSignal<u32>,
}

/// The application: routes for the storefront, the back office and the inspector.
#[component]
pub fn App() -> impl IntoView {
    provide_meta_context();
    provide_context(CartState {
        count: RwSignal::new(crate::mock::CART_ITEMS),
    });

    view! {
        <Stylesheet id="leptos" href="/pkg/pawtrace.css"/>
        <Router>
            <Routes fallback=NotFound>
                <Route path=path!("") view=HomePage/>
                <Route path=path!("/product/:sku") view=ProductPage/>
                <Route path=path!("/checkout") view=CheckoutPage/>
                <Route path=path!("/orders/:id") view=OrderPage/>
                <ParentRoute path=path!("/admin") view=AdminShell>
                    <Route path=path!("") view=AdminOverview/>
                    <Route path=path!("finance") view=AdminFinance/>
                    <Route path=path!("inventory") view=AdminInventory/>
                    <Route path=path!("customers") view=AdminCustomers/>
                    <Route path=path!("analytics") view=AdminAnalytics/>
                </ParentRoute>
                <Route path=path!("/inspector") view=InspectorPage/>
            </Routes>
        </Router>
    }
}
