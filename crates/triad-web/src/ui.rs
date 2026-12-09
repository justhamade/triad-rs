//! What the web app shows for each command, as data: the forms each view renders, the page
//! and live routes, and the live queries. `cargo triad query ui_for Aggregate.Command` reads it
//! from `triad.ui.json`, which a test in the web crate keeps current with
//! [`assert_ui_snapshot`].
//!
//! ```ignore
//! #[test]
//! fn the_ui_manifest_is_current() {
//!     let manifest = my_web::app(runtime()).ui_manifest();
//!     triad_web::assert_ui_snapshot(
//!         &manifest,
//!         &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("triad.ui.json"),
//!     );
//! }
//! ```

use std::path::Path;

use serde::{Deserialize, Serialize};

/// Every feature and live query of one [`WebApp`](crate::WebApp).
///
/// ```
/// use std::sync::Arc;
///
/// use bank::Account;
/// use triad_runtime::{MemoryStore, Runtime};
/// use triad_web::maud::html;
/// use triad_web::{CommandForm, Feature, WebApp};
///
/// let runtime = Arc::new(Runtime::new(&bank::app(), MemoryStore::new()));
/// let web = WebApp::new(runtime).feature(Feature::<Account, _>::new(|view| {
///     CommandForm::new::<Account>(view.id, "Deposit").render(html! { button { "Deposit" } })
/// }));
/// let manifest = web.ui_manifest();
/// assert_eq!(manifest.app, "bank");
/// assert_eq!(manifest.features.len(), 1);
/// assert!(manifest.live_queries.is_empty());
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiManifest {
    /// The catalog's app name, so the model binary only reads its own manifest.
    pub app: String,
    /// One entry per [`Feature`](crate::Feature), in mount order.
    pub features: Vec<UiFeature>,
    /// Live queries mounted with [`WebApp::live_query`](crate::WebApp::live_query).
    pub live_queries: Vec<UiLiveQuery>,
}

/// One aggregate's pages.
///
/// ```
/// use std::sync::Arc;
///
/// use bank::Account;
/// use triad_runtime::{MemoryStore, Runtime};
/// use triad_web::maud::html;
/// use triad_web::{Feature, WebApp};
///
/// let runtime = Arc::new(Runtime::new(&bank::app(), MemoryStore::new()));
/// let web = WebApp::new(runtime).feature(Feature::<Account, _>::new(|_| html! { p { "hi" } }));
/// let feature = &web.ui_manifest().features[0];
/// assert_eq!(feature.aggregate, "Account");
/// assert_eq!(feature.page, "/accounts/{id}");
/// assert_eq!(feature.commands, "/accounts/{id}/commands/{variant}");
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiFeature {
    /// Aggregate name.
    pub aggregate: String,
    /// `GET` of the page, for example `/accounts/{id}`.
    pub page: String,
    /// `POST` of every form, for example `/accounts/{id}/commands/{variant}`.
    pub commands: String,
    /// The main view (`name` empty) and every named view.
    pub views: Vec<UiView>,
}

/// One view and the forms it renders in the feature's example states.
///
/// ```
/// use std::sync::Arc;
///
/// use bank::Account;
/// use triad_runtime::{MemoryStore, Runtime};
/// use triad_web::maud::html;
/// use triad_web::{CommandForm, Feature, WebApp};
///
/// let runtime = Arc::new(Runtime::new(&bank::app(), MemoryStore::new()));
/// let feature = Feature::<Account, _>::new(|view| {
///     CommandForm::new::<Account>(view.id, "Open").render(html! { button { "Open" } })
/// })
/// .view("badge", |view| html! { span { (view.state.balance_cents) } });
/// let manifest = WebApp::new(runtime).feature(feature).ui_manifest();
/// let views = &manifest.features[0].views;
/// assert_eq!(views[0].name, "");
/// assert_eq!(views[0].live, "/accounts/{id}/live");
/// assert_eq!(views[0].forms, ["Account.Open"]);
/// assert_eq!(views[1].name, "badge");
/// assert!(views[1].forms.is_empty());
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiView {
    /// View name; empty for the main view.
    pub name: String,
    /// SSE route that sends this view again when the aggregate changes.
    pub live: String,
    /// `Aggregate.Variant` of every form found, sorted, each once.
    pub forms: Vec<String>,
}

/// One live query and its SSE route.
///
/// ```
/// use std::sync::Arc;
///
/// use triad_http::QueryRoute;
/// use triad_runtime::{MemoryStore, Runtime};
/// use triad_web::WebApp;
///
/// let runtime = Arc::new(Runtime::new(&bank::app(), MemoryStore::new()));
/// let manifest = WebApp::new(runtime).live_query(QueryRoute::new("Balance")).ui_manifest();
/// assert_eq!(manifest.live_queries[0].query, "Balance");
/// assert_eq!(manifest.live_queries[0].live, "/accounts/{id}/balance/live");
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UiLiveQuery {
    /// Query name.
    pub query: String,
    /// `GET` SSE route, for example `/accounts/{id}/balance/live`.
    pub live: String,
}

/// Compares `manifest` with the file at `path`. With `TRIAD_UPDATE=1` (not in CI) it writes
/// the file instead, like the catalog snapshot. A missing file is written on the first run
/// outside CI, so a new project's tests pass; commit it.
///
/// # Panics
/// When the file differs and `TRIAD_UPDATE` is not set, or is missing in CI.
///
/// ```
/// use triad_web::{UiManifest, assert_ui_snapshot};
///
/// let manifest = UiManifest { app: "bank".into(), ..UiManifest::default() };
/// let path = std::env::temp_dir().join(format!("triad-ui-doc-{}.json", std::process::id()));
/// // The committed file: what a first run (or `TRIAD_UPDATE=1`) writes.
/// std::fs::write(&path, serde_json::to_string_pretty(&manifest).unwrap() + "\n").unwrap();
/// assert_ui_snapshot(&manifest, &path); // equal: passes
/// # std::fs::remove_file(&path).ok();
/// ```
#[track_caller]
pub fn assert_ui_snapshot(manifest: &UiManifest, path: &Path) {
    let mut actual = serde_json::to_string_pretty(manifest).unwrap_or_default();
    actual.push('\n');
    let committed = std::fs::read_to_string(path).ok();
    if committed.as_deref() == Some(actual.as_str()) {
        return;
    }
    let first_run = committed.is_none() && std::env::var_os("CI").is_none();
    if first_run || std::env::var_os("TRIAD_UPDATE").is_some() {
        assert!(
            std::env::var_os("CI").is_none(),
            "TRIAD_UPDATE rewrites the UI manifest and must not be set in CI"
        );
        std::fs::write(path, &actual)
            .unwrap_or_else(|err| panic!("write {}: {err}", path.display()));
        return;
    }
    panic!(
        "{} is not current. Re-run this test with TRIAD_UPDATE=1 and review the diff.\nexpected:\n{actual}",
        path.display()
    );
}
