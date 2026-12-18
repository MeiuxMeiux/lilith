//! NIGHT-LILITH-01: confirming takes a button press. `GET /lists/confirm/{token}` only
//! reads (token known, pending, not expired) and answers a page with one POST form; mail
//! link scanners and prefetch therefore never opt anyone in. `POST` confirms; a repeat
//! POST answers the same page (idempotent). A dead token is 410 on both verbs and is
//! never consumed by a GET. The token is never echoed in the page: the form posts back
//! to its own address. No script, no inline style (CSP); the host wraps `<main>`.
//! NIGHT-LILITH-10: the product name ([`Mail::with_product`]) titles each page and a
//! relative "Back to <product>" link leads to the site root; skin sheet, phone viewport.

use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use lilith_sdk::caps::Ctx;

use super::route::{dispatch, Action, Reply, St};
use super::token::digest;
use crate::Mail;

/// Route path inside the plugin mount.
pub const CONFIRM_PATH: &str = "/lists/confirm/{token}";

/// Where an opt-in token stands, read without changing anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OptIn {
    /// Pending and not expired: the button will confirm.
    Pending,
    /// This token already confirmed the subscription (still confirmed).
    Confirmed,
    /// Unknown, replaced, expired, or the subscription moved on.
    Dead,
}

/// Read-only look at an opt-in token. A database error is `None`.
pub fn opt_in<H>(ctx: &Ctx<'_, H>, token: &str, now_ms: i64) -> Option<OptIn> {
    let rows: Vec<(String, Option<i64>, Option<i64>)> = ctx
        .all(
            "SELECT status, optin_exp_ms, optin_used_ms FROM mail_subscriptions
             WHERE optin_hash = ?1",
            &[&digest(token)],
        )
        .ok()?;
    Some(match rows.into_iter().next() {
        Some((s, _, Some(_))) if s == "confirmed" => OptIn::Confirmed,
        Some((s, Some(exp), None)) if s == "pending" && now_ms < exp => OptIn::Pending,
        _ => OptIn::Dead,
    })
}

/// `Action::Check`: pending or already confirmed = `Done`, dead = `Refused`.
pub fn check<H>(ctx: &Ctx<'_, H>, token: &str, now_ms: i64) -> Reply {
    match opt_in(ctx, token, now_ms) {
        Some(OptIn::Pending | OptIn::Confirmed) => Reply::Done,
        Some(OptIn::Dead) => Reply::Refused,
        None => Reply::Failed,
    }
}

impl Mail {
    /// Host wiring: the product name the public list pages show (escaped on output).
    pub fn with_product(mut self, name: &str) -> Self {
        self.product = Some(name.trim().into()).filter(|n: &std::sync::Arc<str>| !n.is_empty());
        self
    }
}

pub(super) fn mount(r: Router, st: St) -> Router {
    r.route(CONFIRM_PATH, get(ask).post(confirm).with_state(st))
}

async fn ask(State(st): State<St>, Path(t): Path<String>, req: Request) -> Response {
    answer(&st, Action::Check, t, &req, ASK)
}

async fn confirm(State(st): State<St>, Path(t): Path<String>, req: Request) -> Response {
    answer(&st, Action::Confirm, t, &req, DONE)
}

fn answer(st: &St, action: Action, token: String, req: &Request, page: &str) -> Response {
    let mut res = match dispatch(st, action, token, req) {
        Err(code) => code.into_response(),
        Ok(Reply::Done) => page_response(st, StatusCode::OK, page),
        Ok(Reply::Refused) => page_response(st, StatusCode::GONE, GONE),
        Ok(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    res
}

fn page_response(st: &St, code: StatusCode, body: &str) -> Response {
    let (title, home) = match st.product.as_deref().map(escape) {
        Some(p) => (format!("Confirm: {p}"), p),
        None => ("Confirm".to_owned(), "the home page".to_owned()),
    };
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <meta name=\"robots\" content=\"noindex\"><title>{title}</title>\
         <link rel=\"stylesheet\" href=\"/assets/skin.css\"></head>\
         <body><main class=\"li-confirm\">{body}\
         <p class=\"li-confirm-home\"><a href=\"/\">Back to {home}</a></p></main></body></html>"
    );
    let ct = [(header::CONTENT_TYPE, "text/html; charset=utf-8")];
    (code, ct, html).into_response()
}

/// HTML text escape for the host's product name.
fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// The GET page: one sentence and one button that posts back to this address.
pub const ASK: &str = "<h1>Confirm your subscription</h1>\
<p>Confirm you want this mail. Nothing happens until you press the button.</p>\
<form class=\"li-contact li-confirm-form\" method=\"post\">\
<button type=\"submit\" class=\"li-contact-send\">Confirm</button></form>";

/// The POST answer (first time and every repeat).
pub const DONE: &str = "<h1>You are in</h1>\
<p>Your subscription is confirmed. You can leave any time from the link in each mail.</p>";

/// A dead token, on either verb.
pub const GONE: &str = "<h1>This link has expired</h1>\
<p>The link is old, already used or not valid. Subscribe again to get a new one.</p>";
