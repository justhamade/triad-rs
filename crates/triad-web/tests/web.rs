//! The web adapter end to end over the bank example: pages, forms, live updates, security.

use std::num::NonZeroU64;
use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use bank::{Account, AccountCommand, Status};
use http_body_util::BodyExt as _;
use sha2::{Digest as _, Sha256};
use tower::ServiceExt as _;
use triad_core::Ctx;
use triad_http::{Problem, QueryRoute};
use triad_runtime::{MemoryStore, ProjectionRunner, Runtime};
use triad_web::prelude::*;
use triad_web::{WebApp, assets};

fn account(view: View<'_, Account>) -> Markup {
    let state = view.state;
    html! {
        p.balance { "Balance: " (state.balance_cents) }
        @if state.status == Status::New {
            (CommandForm::new::<Account>(view.id, "Open").render(html! {
                input name="owner" required;
                input name="overdraft_limit_cents" type="number" value="0";
                button { "Open" }
            }))
        } @else {
            (CommandForm::new::<Account>(view.id, "Deposit").render(html! {
                input name="amount_cents" type="number" min="1";
                button { "Deposit" }
            }))
        }
    }
}

fn web() -> WebApp<MemoryStore> {
    let runtime = Arc::new(Runtime::new(&bank::app(), MemoryStore::new()));
    let open = Account {
        status: Status::Open,
        ..Account::default()
    };
    WebApp::new(runtime).feature(
        Feature::new(account)
            .example("new", Account::default())
            .example("open", open),
    )
}

fn form(uri: &str, body: &str) -> Request<Body> {
    Request::post(uri)
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .header("datastar-request", "true")
        .body(Body::from(body.to_owned()))
        .unwrap()
}

async fn send(app: &Router, request: Request<Body>) -> (StatusCode, String) {
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, String::from_utf8_lossy(&bytes).into_owned())
}

#[test]
fn the_vendored_datastar_bundle_matches_its_checksum() {
    let bytes = include_bytes!("../assets/datastar-1.0.4.js");
    let digest = Sha256::digest(bytes);
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    assert_eq!(hex, assets::DATASTAR_SHA256);
}

#[test]
fn every_form_matches_the_catalog() {
    assert_eq!(web().check_forms(), []);
}

#[tokio::test]
async fn the_page_renders_the_view_inside_a_live_region() {
    let app = web().build();
    let (status, html) = send(
        &app,
        Request::get("/accounts/a1").body(Body::empty()).unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        html.contains(r#"data-init="@get('/accounts/a1/live')""#),
        "{html}"
    );
    assert!(
        html.contains(r#"<div id="account-a1" class="triad-view" data-version="0">"#),
        "{html}"
    );
    assert!(html.contains(r#"data-triad-command="Account.Open""#));
    let response = app
        .clone()
        .oneshot(Request::get("/accounts/a1").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let csp = response.headers()[header::CONTENT_SECURITY_POLICY]
        .to_str()
        .unwrap();
    assert!(csp.contains("script-src 'self' 'unsafe-eval'"));
}

#[tokio::test]
async fn a_form_runs_its_command_and_patches_the_view() {
    let app = web().build();
    let (status, sse) = send(
        &app,
        form(
            "/accounts/a1/commands/Open",
            "owner=ada&overdraft_limit_cents=0&_triad_key=k1",
        ),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        sse.starts_with("event: datastar-patch-elements\ndata: mode replace\n"),
        "{sse}"
    );
    assert!(sse.contains("data-version=\"1\""), "{sse}");
    assert!(
        sse.contains("Account.Deposit"),
        "the open account shows the deposit form: {sse}"
    );

    // The same key again (a double click) runs once.
    let (_, again) = send(
        &app,
        form(
            "/accounts/a1/commands/Open",
            "owner=ada&overdraft_limit_cents=0&_triad_key=k1",
        ),
    )
    .await;
    assert!(again.contains("data-version=\"1\""), "{again}");
}

#[tokio::test]
async fn a_rejected_command_shows_its_message_in_the_form() {
    let app = web().build();
    let (_, sse) = send(
        &app,
        form(
            "/accounts/a1/commands/Deposit",
            "amount_cents=5&_triad_key=k",
        ),
    )
    .await;
    assert!(
        sse.contains(r#"<p id="account-a1-deposit-error" class="triad-error""#),
        "{sse}"
    );
    assert!(
        sse.contains("account.not_open"),
        "debug builds show the code: {sse}"
    );
    assert!(
        sse.contains(r#"id="account-a1-deposit-key""#),
        "a fresh key is sent: {sse}"
    );
}

#[tokio::test]
async fn a_bad_field_is_explained_in_debug_builds() {
    let app = web().build();
    let (status, sse) = send(&app, form("/accounts/a1/commands/Deposit", "amount=5")).await;
    assert_eq!(status, StatusCode::OK);
    assert!(sse.contains("This form could not be sent."), "{sse}");
    assert!(sse.contains("did you mean `amount_cents`?"), "{sse}");
}

#[tokio::test]
async fn commands_need_a_same_site_datastar_request() {
    let app = web().build();
    let request = Request::post("/accounts/a1/commands/Open")
        .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(Body::from("owner=ada&overdraft_limit_cents=0"))
        .unwrap();
    let (status, _) = send(&app, request).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn assets_are_served_compressed_and_cached() {
    let app = web().build();
    let response = app
        .clone()
        .oneshot(
            Request::get(assets::DATASTAR_PATH)
                .header(header::ACCEPT_ENCODING, "gzip")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CONTENT_ENCODING], "gzip");
    assert!(
        response.headers()[header::CACHE_CONTROL]
            .to_str()
            .unwrap()
            .contains("immutable")
    );
}

#[tokio::test]
async fn a_live_view_receives_changes_made_elsewhere() {
    let app = web().build();
    let response = app
        .clone()
        .oneshot(
            Request::get("/accounts/a1/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/event-stream"
    );
    let mut body = response.into_body();
    let first = next_text(&mut body).await;
    assert!(first.contains("data-version=\"0\""), "{first}");

    send(
        &app,
        form(
            "/accounts/a1/commands/Open",
            "owner=ada&overdraft_limit_cents=0",
        ),
    )
    .await;
    let update = next_text(&mut body).await;
    assert!(update.contains("data-version=\"1\""), "{update}");
}

async fn next_text(body: &mut Body) -> String {
    let frame = tokio::time::timeout(Duration::from_secs(5), body.frame())
        .await
        .expect("an event within 5s")
        .expect("the stream is open")
        .expect("no body error");
    String::from_utf8_lossy(frame.data_ref().expect("a data frame")).into_owned()
}

#[tokio::test]
async fn live_streams_are_gzipped_and_each_event_decodes_on_arrival() {
    use std::io::Read as _;
    let app = web().build();
    let response = app
        .clone()
        .oneshot(
            Request::get("/accounts/a1/live")
                .header(header::ACCEPT_ENCODING, "gzip")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.headers()[header::CONTENT_ENCODING], "gzip");
    let mut body = response.into_body();
    let frame = tokio::time::timeout(Duration::from_secs(5), body.frame())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let compressed = frame.into_data().unwrap();
    // The stream is not finished, so read what the sync flush made available.
    let mut decoder = flate2::read::GzDecoder::new(&compressed[..]);
    let mut text = String::new();
    let _ = decoder.read_to_string(&mut text);
    assert!(
        text.starts_with("event: datastar-patch-elements\n"),
        "{text}"
    );
    assert!(text.contains("data-version=\"0\""), "{text}");
}

fn live_app() -> (Router, Arc<MemoryStore>, ProjectionRunner<Arc<MemoryStore>>) {
    let store = Arc::new(MemoryStore::new());
    let runtime = Arc::new(Runtime::new(&bank::app(), Arc::clone(&store)));
    let router = WebApp::new(runtime)
        .live_query(QueryRoute::new("Balance"))
        .build();
    let runner = ProjectionRunner::new(&bank::app(), Arc::clone(&store));
    (router, store, runner)
}

async fn sse(app: &Router, uri: &str) -> Body {
    let response = app
        .clone()
        .oneshot(Request::get(uri).body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(
        response.headers()[header::CONTENT_TYPE],
        "text/event-stream"
    );
    response.into_body()
}

#[tokio::test]
async fn two_clients_on_one_live_query_both_get_the_update() {
    let (app, store, runner) = live_app();
    let mut first = sse(&app, "/accounts/a1/balance/live").await;
    let mut second = sse(&app, "/accounts/a1/balance/live").await;
    let opening = next_text(&mut first).await;
    let other = next_text(&mut second).await;
    assert!(opening.contains("not found"), "{opening}");
    assert!(other.contains("not found"), "{other}");

    deposit(&store, 500).await;
    runner.catch_up().await.unwrap();
    let left = next_text(&mut first).await;
    let right = next_text(&mut second).await;
    assert!(left.contains("500"), "{left}");
    assert!(right.contains("500"), "{right}");
    assert!(runner.folded_to("AccountBalance").await.unwrap() > 0);
}

#[tokio::test]
async fn a_reconnecting_client_gets_the_current_answer() {
    let (app, store, runner) = live_app();
    deposit(&store, 500).await;
    runner.catch_up().await.unwrap();
    let mut body = sse(&app, "/accounts/a1/balance/live").await;
    let current = next_text(&mut body).await;
    assert!(
        current.contains("500"),
        "the first frame is the current answer, not an empty one: {current}"
    );
    // Datastar appends ?datastar={} to the GET. That must not change the element id.
    let mut with_datastar = sse(&app, "/accounts/a1/balance/live?datastar=%7B%7D").await;
    let patched = next_text(&mut with_datastar).await;
    assert!(patched.contains("id=\"query-balance-id-a1\""), "{patched}");
}

#[tokio::test]
async fn a_missed_wakeup_still_ends_current() {
    let (app, store, runner) = live_app();
    let mut body = sse(&app, "/accounts/a1/balance/live").await;
    let opening = next_text(&mut body).await;
    assert!(opening.contains("not found"), "{opening}");

    store.set_change_notifications(false);
    deposit(&store, 100).await;
    runner.catch_up().await.unwrap();
    deposit(&store, 50).await;
    runner.catch_up().await.unwrap();
    let early = tokio::time::timeout(Duration::from_millis(200), body.frame()).await;
    assert!(
        early.is_err(),
        "the two commits were silent; the page must not stick on the first one"
    );

    store.set_change_notifications(true);
    store.wake();
    let current = next_text(&mut body).await;
    assert!(
        current.contains("150"),
        "one later wake re-runs the query and ends current: {current}"
    );
    assert!(
        !current.contains("\"balance_cents\":100"),
        "the missed middle answer is not what the page shows: {current}"
    );
}

#[tokio::test]
async fn a_live_query_is_not_mounted_until_the_app_registers_it() {
    let runtime = Arc::new(Runtime::new(&bank::app(), MemoryStore::new()));
    let app = WebApp::new(runtime).build();
    let response = app
        .oneshot(
            Request::get("/accounts/a1/balance/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn a_denying_authorize_refuses_the_live_query() {
    let runtime = Arc::new(Runtime::new(&bank::app(), MemoryStore::new()));
    let app = WebApp::new(runtime)
        .live_query(
            QueryRoute::new("Balance")
                .authorize(|_| Err(Problem::new(StatusCode::FORBIDDEN, "triad.forbidden", "no"))),
        )
        .build();
    let response = app
        .oneshot(
            Request::get("/accounts/a1/balance/live")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn an_undeclared_live_query_parameter_is_rejected() {
    let (app, _store, _runner) = live_app();
    let response = app
        .oneshot(
            Request::get("/accounts/a1/balance/live?extra=1")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
}

async fn deposit(store: &Arc<MemoryStore>, cents: u64) {
    let runtime = Runtime::new(&bank::app(), Arc::clone(store));
    let id = "a1".to_owned();
    let version = runtime.load::<Account>(&id).await.unwrap().version;
    if version == 0 {
        runtime
            .execute::<Account>(
                &id,
                &AccountCommand::Open {
                    owner: "ada".into(),
                    overdraft_limit_cents: 0,
                },
                &Ctx::default(),
            )
            .await
            .unwrap();
    }
    runtime
        .execute::<Account>(
            &id,
            &AccountCommand::Deposit {
                amount_cents: NonZeroU64::new(cents).expect("cents"),
            },
            &Ctx::default(),
        )
        .await
        .unwrap();
}
