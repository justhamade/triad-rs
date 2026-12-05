//! Sign-up, login, logout and the profile. Passwords are checked here and stored as Argon2id
//! hashes. The domain commands carry the name and email only.

use axum::Router;
use axum::extract::Form;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode, header::SET_COOKIE};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde::Deserialize;
use triad_core::Ctx;
use triad_http::Shared;
use triad_runtime::Store;
use triad_web::maud::{Markup, html};
use triad_web::{CommandForm, Feature, View, WebApp};

use pawtrace::customer::{Customer, CustomerCommand, Register, SaveAddress, UpdateProfile};
use pawtrace::views::CustomerRow;

use crate::accounts::{self, Accounts, DEMO_CUSTOMER_EMAIL, DEMO_CUSTOMER_PASSWORD};
use crate::components::button::{ButtonProps, button};
use crate::components::form_field::{FormFieldProps, form_field};
use crate::components::input::InputKind;
use crate::driver;
use crate::identity::{self, own_customer, shop_authorize};
use crate::read::query;
use crate::session::{self, Session};
use crate::shell::{ShopNav, respond, shop_page};
use crate::shop::cart::{self, BASE as CART_BASE};

/// Where profile commands are posted.
pub const FORMS: &str = "/account/forms";

/// The profile feature: only the signed-in customer's own id.
pub fn feature<S: Store + 'static>() -> Feature<Customer, S> {
    Feature::new(profile_forms)
        .at(FORMS)
        .authorize(shop_authorize)
        .map_id(own_customer)
}

fn profile_forms(view: View<'_, Customer>) -> Markup {
    let profile = CommandForm::new::<Customer>(view.id, "UpdateProfile").at(FORMS);
    let address = CommandForm::new::<Customer>(view.id, "SaveAddress").at(FORMS);
    html! {
        (profile.render(html! {
            div.stack {
                (field("Name", "name", InputKind::Text, &view.state.name, true))
                (field("Email", "email", InputKind::Email, &view.state.email, true))
                (field("Phone", "phone", InputKind::Tel, &view.state.phone, false))
                (button(&ButtonProps::new("Save profile").busy(triad_web::busy(&profile))))
            }
        }))
        h2.section-title { "Addresses" }
        ul.address-list {
            @for address in &view.state.addresses {
                li { strong { (address.label) } " " (address.line) ", " (address.city) " " (address.postal_code)
                    @if address.default { " · default" }
                }
            }
        }
        (address.render(html! {
            div.stack {
                input type="hidden" name="id" value=(fresh_address_id());
                input type="hidden" name="default" value="true";
                (field("Label", "label", InputKind::Text, "Home", false))
                (field("Street", "line", InputKind::Text, "", true))
                (field("City", "city", InputKind::Text, "", true))
                (field("Postal code", "postal_code", InputKind::Text, "", true))
                (button(&ButtonProps::new("Save address").busy(triad_web::busy(&address))))
            }
        }))
    }
}

/// A labelled field, shared with the back-office login.
pub fn field(label: &str, name: &str, kind: InputKind, value: &str, required: bool) -> Markup {
    let mut props = FormFieldProps::new(label, name).kind(kind);
    if required {
        props = props.required();
    }
    if !value.is_empty() {
        props = props.value(value);
    }
    form_field(&props)
}

fn fresh_address_id() -> String {
    let simple = uuid::Uuid::now_v7().simple().to_string();
    format!("addr_{}", &simple[simple.len() - 8..])
}

/// Shop account routes.
pub fn routes<S: Store + 'static>(runtime: Shared<S>) -> Router {
    Router::new()
        .route("/login", get(login_page).post(login::<S>))
        .route("/signup", get(signup_page).post(signup::<S>))
        .route("/logout", post(logout))
        .route("/account", get(profile::<S>))
        .with_state(runtime)
}

/// Mounts the feature. Called from the shop module.
pub fn mount<S: Store + 'static>(web: WebApp<S>) -> WebApp<S> {
    web.feature(feature())
}

#[derive(Deserialize)]
struct LoginForm {
    email: String,
    password: String,
}

#[derive(Deserialize)]
struct SignupForm {
    name: String,
    email: String,
    password: String,
}

async fn login_page(headers: HeaderMap) -> Response {
    auth_page(&headers, "Log in", login_form(None)).await
}

async fn signup_page(headers: HeaderMap) -> Response {
    auth_page(&headers, "Create account", signup_form(None)).await
}

async fn auth_page(headers: &HeaderMap, title: &str, body: Markup) -> Response {
    let session = Session::from_headers(headers);
    let cart = html! {};
    respond(
        &session,
        StatusCode::OK,
        shop_page(title, &session, &ShopNav::default(), cart, body),
    )
}

fn login_form(error: Option<&str>) -> Markup {
    html! {
        h1.page-title { "Log in" }
        @if let Some(error) = error { p.form-error role="alert" { (error) } }
        form.stack method="post" action="/login" {
            (field("Email", "email", InputKind::Email, "", true))
            (field("Password", "password", InputKind::Password, "", true))
            (button(&ButtonProps::new("Log in")))
        }
        p.muted { "No account yet? " a.link href="/signup" { "Create one" } }
        p.muted.small { "Demo shopper: " (DEMO_CUSTOMER_EMAIL) " / " (DEMO_CUSTOMER_PASSWORD) ". These are fake passwords, listed in the README." }
    }
}

fn signup_form(error: Option<&str>) -> Markup {
    html! {
        h1.page-title { "Create account" }
        @if let Some(error) = error { p.form-error role="alert" { (error) } }
        form.stack method="post" action="/signup" {
            (field("Name", "name", InputKind::Text, "", true))
            (field("Email", "email", InputKind::Email, "", true))
            (field("Password", "password", InputKind::Password, "", true))
            (button(&ButtonProps::new("Create account")))
        }
        p.muted { "Already registered? " a.link href="/login" { "Log in" } }
    }
}

async fn login<S: Store + 'static>(
    State(runtime): State<Shared<S>>,
    headers: HeaderMap,
    Form(form): Form<LoginForm>,
) -> Response {
    let accounts = Accounts::shared();
    let Ok(account) = accounts.check_customer(&form.email, &form.password) else {
        return auth_page(
            &headers,
            "Log in",
            login_form(Some("That email and password do not match.")),
        )
        .await;
    };
    let session = Session::from_headers(&headers);
    if session.cart_id() != account.cart_id {
        merge_cart(&runtime, &session.cart_id(), &account).await;
    }
    let token = accounts.rotate_shop(session.token(), &account);
    redirect_cookie(
        "/account",
        &accounts::set_cookie(&headers, session::COOKIE_NAME, &token),
    )
}

async fn signup<S: Store + 'static>(
    State(runtime): State<Shared<S>>,
    headers: HeaderMap,
    Form(form): Form<SignupForm>,
) -> Response {
    let session = Session::from_headers(&headers);
    // Make sure the guest token is in the store before sign-up reads it.
    let _ = Accounts::shared().shop(session.token());
    let accounts = Accounts::shared();
    let view = match accounts.sign_up(session.token(), &form.name, &form.email, &form.password) {
        Ok(view) => view,
        Err(error) => {
            return auth_page(&headers, "Create account", signup_form(Some(&error))).await;
        }
    };
    let mut ctx = Ctx::new(driver::now_ms());
    ctx.actor = Some(view.customer_id.clone());
    let command = CustomerCommand::Register(Register {
        name: form.name.trim().to_owned(),
        email: form.email.trim().to_owned(),
    });
    if let Err(error) = runtime
        .execute::<Customer>(&view.customer_id, &command, &ctx)
        .await
    {
        tracing::info!(%error, "sign-up register was refused");
    }
    let token = accounts.rotate_shop(session.token(), &view);
    redirect_cookie(
        "/account",
        &accounts::set_cookie(&headers, session::COOKIE_NAME, &token),
    )
}

async fn logout(headers: HeaderMap) -> Response {
    if let Some(token) = identity::shop_token(&headers) {
        Accounts::shared().close_shop(&token);
    }
    redirect_cookie("/", &accounts::clear_cookie(session::COOKIE_NAME))
}

async fn profile<S: Store + 'static>(
    State(runtime): State<Shared<S>>,
    headers: HeaderMap,
) -> Response {
    let session = Session::from_headers(&headers);
    let cart = cart_badge(&runtime, &session).await;
    if !session.account {
        let body = html! {
            h1.page-title { "Your account" }
            p { "You are checking out as a guest. Create an account to keep a profile, addresses and your order history." }
            p { a.btn.btn-primary href="/signup" { "Create account" } " " a.btn.btn-secondary href="/login" { "Log in" } }
            p { a.link href="/account/orders" { "Orders from this browser" } }
        };
        return respond(
            &session,
            StatusCode::OK,
            shop_page("Your account", &session, &ShopNav::default(), cart, body),
        );
    }
    let row = query::<CustomerRow, S>(
        &runtime,
        "CustomerDetail",
        serde_json::json!({"customer_id": session.customer_id()}),
    )
    .await;
    let customer = loaded_customer(&runtime, &session.customer_id()).await;
    let forms = profile_forms(View {
        id: &session.customer_id(),
        state: &customer,
        version: 0,
    });
    let body = html! {
        h1.page-title { (session.name.clone()) }
        p.muted { (row.as_ref().map(|r| r.email.clone()).unwrap_or_default()) }
        (forms)
        p { a.link href="/account/orders" { "Order history" } }
        form method="post" action="/logout" { button.btn.btn-ghost type="submit" { "Log out" } }
    };
    respond(
        &session,
        StatusCode::OK,
        shop_page("Your account", &session, &ShopNav::default(), cart, body),
    )
}

async fn cart_badge<S: Store + 'static>(runtime: &Shared<S>, session: &Session) -> Markup {
    let id = session.cart_id();
    let loaded = runtime.load::<pawtrace::cart::Cart>(&id).await.ok();
    let (state, version) = loaded.map_or_else(
        || (pawtrace::cart::Cart::default(), 0),
        |loaded| (loaded.state, loaded.version),
    );
    triad_web::live_view::<pawtrace::cart::Cart>(
        CART_BASE,
        &id,
        "badge",
        version,
        cart::badge_view(View {
            id: &id,
            state: &state,
            version,
        }),
    )
}

async fn loaded_customer<S: Store + 'static>(runtime: &Shared<S>, id: &str) -> Customer {
    runtime
        .load::<Customer>(&id.to_owned())
        .await
        .map(|loaded| loaded.state)
        .unwrap_or_default()
}

async fn merge_cart<S: Store + 'static>(
    runtime: &Shared<S>,
    guest_cart: &str,
    account: &accounts::ShopView,
) {
    if guest_cart == account.cart_id {
        return;
    }
    let Ok(guest) = runtime
        .load::<pawtrace::cart::Cart>(&guest_cart.to_owned())
        .await
    else {
        return;
    };
    let lines: Vec<pawtrace::cart::MergeLine> = guest
        .state
        .lines
        .iter()
        .filter(|line| line.line.qty > 0)
        .map(|line| pawtrace::cart::MergeLine {
            sku: line.line.sku.clone(),
            qty: line.line.qty,
        })
        .collect();
    if lines.is_empty() {
        return;
    }
    let mut ctx = Ctx::new(driver::now_ms());
    ctx.actor = Some(account.customer_id.clone());
    ctx.tenant = Some("process".into());
    let command = pawtrace::cart::CartCommand::Merge(pawtrace::cart::Merge {
        from_cart_id: guest_cart.to_owned(),
        lines,
    });
    if runtime
        .execute::<pawtrace::cart::Cart>(&account.cart_id, &command, &ctx)
        .await
        .is_ok()
    {
        let _ = driver::settle(runtime, &driver::now_ms).await;
    }
}

fn redirect_cookie(location: &str, cookie: &str) -> Response {
    Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header(SET_COOKIE, cookie)
        .header("location", location)
        .body(axum::body::Body::empty())
        .unwrap_or_else(|_| StatusCode::SEE_OTHER.into_response())
}

/// Silence unused imports in case a form type is only named in the feature.
#[allow(dead_code)]
fn _types(_: UpdateProfile, _: SaveAddress, _: Path<String>) {}
