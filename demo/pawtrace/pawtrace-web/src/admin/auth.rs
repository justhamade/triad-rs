//! Back-office login. A separate cookie from the shop, so a shopper session cannot open `/admin`.

use axum::extract::Form;
use axum::http::{HeaderMap, StatusCode, header::SET_COOKIE};
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use triad_web::maud::html;

use crate::accounts::{self, Accounts, DEMO_STAFF};
use crate::components::button::{ButtonProps, button};
use crate::components::input::InputKind;
use crate::session::{self, Session};
use crate::shell::respond;
use crate::shop::account::field;

#[derive(Deserialize)]
pub(crate) struct LoginForm {
    email: String,
    password: String,
}

pub(crate) async fn login_page(headers: HeaderMap) -> Response {
    page(&headers, None)
}

pub(crate) async fn login(headers: HeaderMap, Form(form): Form<LoginForm>) -> Response {
    let Ok(staff) = Accounts::shared().check_staff(&form.email, &form.password) else {
        return page(&headers, Some("That email and password do not match."));
    };
    let token = Accounts::shared().open_admin(&staff);
    Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header(
            SET_COOKIE,
            accounts::set_cookie(&headers, session::ADMIN_COOKIE, &token),
        )
        .header("location", "/admin")
        .body(axum::body::Body::empty())
        .unwrap_or_else(|_| StatusCode::SEE_OTHER.into_response())
}

pub(crate) async fn logout(headers: HeaderMap) -> Response {
    if let Some(token) = crate::identity::admin_token(&headers) {
        Accounts::shared().close_admin(&token);
    }
    Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header(SET_COOKIE, accounts::clear_cookie(session::ADMIN_COOKIE))
        .header("location", "/admin/login")
        .body(axum::body::Body::empty())
        .unwrap_or_else(|_| StatusCode::SEE_OTHER.into_response())
}

fn page(headers: &HeaderMap, error: Option<&str>) -> Response {
    let session = Session::from_headers(headers);
    let body = html! {
        h1.page-title { "Back office" }
        @if let Some(error) = error { p.form-error role="alert" { (error) } }
        form.stack method="post" action="/admin/login" {
            (field("Email", "email", InputKind::Email, "", true))
            (field("Password", "password", InputKind::Password, "", true))
            (button(&ButtonProps::new("Log in")))
        }
        ul.muted.small {
            @for staff in DEMO_STAFF {
                li { (staff.role) ": " (staff.email) " / " (staff.password) }
            }
        }
        p.muted.small { "These are fake demo passwords, listed in the README. A shop account cannot open this page." }
    };
    respond(
        &session,
        StatusCode::OK,
        crate::shell::admin_page("Log in", session.theme, "/admin", &session.name, body),
    )
}
