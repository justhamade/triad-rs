//! Session middleware and the authorize hooks the features and queries call.
//!
//! The middleware strips any client-supplied identity header, then sets them from the cookie's
//! server-side session. Query `authorize` / `scope` and `Feature::authorize` read those headers,
//! so a forged header or another customer's id does not get through.

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, Request, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use triad_core::Ctx;
use triad_http::{Problem, QueryRoute, Shared};
use triad_runtime::Store;
use triad_web::Denied;

use crate::accounts::{self, Accounts};
use crate::driver;
use crate::session::{self, ADMIN_COOKIE, COOKIE_NAME};

/// Runs before every page, command and query. Client-supplied actor and identity headers are
/// removed; the cookie is the only credential.
pub async fn identify(request: Request<Body>, next: Next) -> Response {
    let (mut parts, body) = request.into_parts();
    scrub(&mut parts.headers);
    let accounts = Accounts::shared();
    if let Some(token) = accounts::shop_cookie(&parts.headers) {
        if let Some(shop) = accounts.shop(token) {
            insert(
                &mut parts.headers,
                pawtrace::access::HDR_CUSTOMER,
                &shop.customer_id,
            );
            insert(
                &mut parts.headers,
                pawtrace::access::HDR_CART,
                &shop.cart_id,
            );
            if shop.account {
                insert(&mut parts.headers, "x-pawtrace-account", "1");
                if !shop.name.is_empty() {
                    insert(&mut parts.headers, pawtrace::access::HDR_NAME, &shop.name);
                }
            }
        }
    }
    if let Some(token) = accounts::admin_cookie(&parts.headers) {
        if let Some(admin) = accounts.admin(token) {
            insert(
                &mut parts.headers,
                pawtrace::access::HDR_STAFF,
                &admin.staff_id,
            );
            insert(&mut parts.headers, pawtrace::access::HDR_ROLE, &admin.role);
            insert(&mut parts.headers, pawtrace::access::HDR_NAME, &admin.name);
            insert(&mut parts.headers, "x-actor", &admin.name);
            insert(&mut parts.headers, "x-tenant", &admin.role);
        }
    }
    next.run(Request::from_parts(parts, body)).await
}

fn scrub(headers: &mut HeaderMap) {
    for name in [
        pawtrace::access::HDR_CUSTOMER,
        pawtrace::access::HDR_CART,
        pawtrace::access::HDR_STAFF,
        pawtrace::access::HDR_ROLE,
        pawtrace::access::HDR_NAME,
        "x-pawtrace-account",
        "x-actor",
        "x-tenant",
    ] {
        headers.remove(name);
    }
}

fn insert(headers: &mut HeaderMap, name: &'static str, value: &str) {
    if let Ok(value) = HeaderValue::from_str(value) {
        headers.insert(name, value);
    }
}

/// Shop commands: the signed cookie's customer, and the cart id in `ctx.tenant` so `map_id`
/// can refuse another cart.
pub fn shop_authorize(headers: &HeaderMap) -> Result<Ctx, Denied> {
    let customer = headers
        .get(pawtrace::access::HDR_CUSTOMER)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| Denied::unauthenticated("Reload the page to start a session."))?;
    let cart = headers
        .get(pawtrace::access::HDR_CART)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    let mut ctx = Ctx::new(driver::now_ms());
    ctx.actor = Some(customer.to_owned());
    ctx.tenant = Some(cart.to_owned());
    Ok(ctx)
}

/// The cart id in the path must be this session's cart.
pub fn own_cart(ctx: &Ctx, raw: &str) -> Result<String, Denied> {
    match ctx.tenant.as_deref() {
        Some(cart) if cart == raw => Ok(raw.to_owned()),
        _ => Err(Denied::forbidden("That cart belongs to someone else.")),
    }
}

/// The customer id in the path must be this session's customer.
pub fn own_customer(ctx: &Ctx, raw: &str) -> Result<String, Denied> {
    match ctx.actor.as_deref() {
        Some(customer) if customer == raw => Ok(raw.to_owned()),
        _ => Err(Denied::forbidden("That account belongs to someone else.")),
    }
}

/// Staff commands. `allowed` is `admin`, `ops`, `support`.
pub fn staff_authorize(
    allowed: &'static [&'static str],
) -> impl Fn(&HeaderMap) -> Result<Ctx, Denied> + Clone {
    move |headers: &HeaderMap| {
        let role = headers
            .get(pawtrace::access::HDR_ROLE)
            .and_then(|value| value.to_str().ok())
            .filter(|value| !value.is_empty())
            .ok_or_else(|| Denied::unauthenticated("Sign in to the back office."))?;
        if !allowed.contains(&role) {
            return Err(Denied::forbidden("Your role cannot do that."));
        }
        let name = headers
            .get(pawtrace::access::HDR_NAME)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("Staff");
        let mut ctx = Ctx::new(driver::now_ms());
        ctx.actor = Some(name.to_owned());
        ctx.tenant = Some(role.to_owned());
        Ok(ctx)
    }
}

/// A live or JSON query route that uses the declaration's authorize and scope hooks.
pub fn guarded_query<S: Store + 'static>(runtime: &Shared<S>, name: &str) -> QueryRoute<S> {
    let mut route = QueryRoute::new(name);
    let public = matches!(name, "ProductDetail" | "Catalog" | "BestSellers");
    if let Some(declaration) = runtime.queries().iter().find(|query| query.name() == name) {
        if let Some(hook) = declaration.authorize_hook().cloned() {
            route = route.authorize(move |headers| {
                hook(&header_view(headers)).map_err(|failure| {
                    Problem::new(
                        StatusCode::from_u16(failure.status).unwrap_or(StatusCode::UNAUTHORIZED),
                        "triad.unauthorized",
                        failure.detail,
                    )
                })
            });
        }
        if declaration.authorize_hook().is_none() && !public {
            route = route.authorize(|headers| {
                if headers.get(pawtrace::access::HDR_STAFF).is_some()
                    && headers.get(pawtrace::access::HDR_ROLE).is_some()
                {
                    Ok(())
                } else {
                    Err(Problem::new(
                        StatusCode::UNAUTHORIZED,
                        "triad.unauthorized",
                        "Sign in to the back office.",
                    ))
                }
            });
        }
        if let Some(hook) = declaration.scope_hook().cloned() {
            route = route.scope(move |headers, params| {
                hook(&header_view(headers), params).map_err(|failure| {
                    Problem::new(
                        StatusCode::from_u16(failure.status).unwrap_or(StatusCode::FORBIDDEN),
                        "triad.unauthorized",
                        failure.detail,
                    )
                })
            });
        }
    }
    route
}

fn header_view(headers: &HeaderMap) -> triad_core::query::HeaderView {
    triad_core::query::HeaderView::new(headers.iter().filter_map(|(name, value)| {
        value
            .to_str()
            .ok()
            .map(|text| (name.as_str().to_owned(), text.to_owned()))
    }))
}

/// Redirects an unsigned staff request to the login page. Datastar gets 401.
pub async fn require_staff(request: Request<Body>, next: Next) -> Response {
    if accounts::admin_cookie(request.headers())
        .is_some_and(|token| Accounts::shared().admin(token).is_some())
        || request.uri().path() == "/admin/login"
    {
        return next.run(request).await;
    }
    if request.headers().contains_key("datastar-request") {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    Response::builder()
        .status(StatusCode::SEE_OTHER)
        .header("location", "/admin/login")
        .body(Body::empty())
        .unwrap_or_else(|_| StatusCode::UNAUTHORIZED.into_response())
}

/// Shop cookie currently on the request, if any.
#[allow(dead_code)]
pub fn shop_token(headers: &HeaderMap) -> Option<String> {
    session::cookie(headers, COOKIE_NAME)
        .filter(|token| session::valid_token(token))
        .map(str::to_owned)
}

/// Staff cookie currently on the request.
pub fn admin_token(headers: &HeaderMap) -> Option<String> {
    session::cookie(headers, ADMIN_COOKIE)
        .filter(|token| session::valid_token(token))
        .map(str::to_owned)
}
