//! W3-06b public subscribe: `GET /lists/subscribe?list=<slug>` renders the form,
//! `POST /lists/subscribe` (`list`, `email`) subscribes through double opt-in: a pending
//! row plus one confirm mail queued in the outbox (the drain sends it, under its cap).
//!
//! The host guards the POST (bot checks) and hands the form its hidden fields in two
//! request headers it sets itself and strips from the outside: [`GUARD_HEADER`]
//! (`name=value&...`, rendered as hidden inputs) and [`TRAP_HEADER`] (the honeypot
//! name). Every answer that is not a server failure is [`SUBSCRIBED_BODY`], so a bad
//! address, an unknown list or an already-confirmed reader look like a real success.

use axum::body::to_bytes;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use std::net::SocketAddr;

use super::route::{Action, Call, Reply, St};
use super::urlform::{esc, field, parse};

/// Route path inside the plugin mount.
pub const FORM_PATH: &str = "/lists/subscribe";
/// Host-set request header: the hidden guard fields, `name=value&...`.
pub const GUARD_HEADER: &str = "x-lilith-guard";
/// Host-set request header: the honeypot field name.
pub const TRAP_HEADER: &str = "x-lilith-guard-trap";
/// Content type of every subscribe success (real or not).
pub const SUBSCRIBED_TYPE: &str = "text/html; charset=utf-8";
/// Body of every subscribe success (real or not).
pub const SUBSCRIBED_BODY: &str = "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
<title>Check your inbox</title></head><body><main><h1>Check your inbox</h1>\
<p>If that address can join this list, a confirmation link is on its way.</p></main></body></html>";

const MAX_BODY: usize = 16 * 1024;

pub(super) fn mount(r: Router, st: St) -> Router {
    r.route(FORM_PATH, get(page).post(post).with_state(st))
}

pub(super) fn slug_ok(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 64
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
}

async fn page(State(st): State<St>, req: Request) -> Response {
    if st.run.is_none() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let q = parse(req.uri().query().unwrap_or(""));
    let list = field(&q, "list");
    if !slug_ok(list) {
        return StatusCode::NOT_FOUND.into_response();
    }
    let html = render(list, req.headers());
    ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response()
}

/// The form: hidden inputs, the honeypot off-screen (`li-hp`), one labelled address field
/// and a submit button, in the site sheet's contact classes (OH-08c: the host wraps the
/// `<main>` in the site chrome). No inline script or style.
fn render(list: &str, h: &HeaderMap) -> String {
    let get = |n: &str| h.get(n).and_then(|v| v.to_str().ok()).unwrap_or("");
    let mut hidden = format!(
        "<input type=\"hidden\" name=\"list\" value=\"{}\">",
        esc(list)
    );
    for (k, v) in parse(get(GUARD_HEADER)) {
        hidden.push_str(&format!(
            "<input type=\"hidden\" name=\"{}\" value=\"{}\">",
            esc(&k),
            esc(&v)
        ));
    }
    let trap = get(TRAP_HEADER);
    if !trap.is_empty() {
        hidden.push_str(&format!(
            "<div class=\"li-hp\" aria-hidden=\"true\" hidden><label>Leave empty \
             <input type=\"text\" name=\"{}\" value=\"\" tabindex=\"-1\" autocomplete=\"off\">\
             </label></div>",
            esc(trap)
        ));
    }
    format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>Subscribe</title></head>\
         <body><main><h1>Subscribe</h1>\
         <form class=\"li-contact li-subscribe-form\" method=\"post\" action=\"/p/mail{FORM_PATH}\">\
         {hidden}<label class=\"li-field li-contact-email\"><span>Email</span>\
         <input type=\"email\" name=\"email\" maxlength=\"200\" autocomplete=\"email\" required>\
         </label><button type=\"submit\" class=\"li-contact-send\">Subscribe</button></form>\
         </main></body></html>"
    )
}

async fn post(State(st): State<St>, req: Request) -> Response {
    let Some(run) = st.run.clone() else {
        return StatusCode::NOT_FOUND.into_response();
    };
    if !st.lim.admit() {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let ip = req
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .map(|c| c.0.ip().to_string());
    let Ok(body) = to_bytes(req.into_body(), MAX_BODY).await else {
        return StatusCode::PAYLOAD_TOO_LARGE.into_response();
    };
    let token = String::from_utf8_lossy(&body).into_owned();
    let call = Call {
        action: Action::Subscribe,
        token,
        ip,
    };
    match run(call) {
        Reply::Failed => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
        _ => subscribed(),
    }
}

/// The one success answer (the host's bot policy fakes the very same).
pub fn subscribed() -> Response {
    ([(header::CONTENT_TYPE, SUBSCRIBED_TYPE)], SUBSCRIBED_BODY).into_response()
}
