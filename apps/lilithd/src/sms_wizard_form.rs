//! W5-09b approve/run forms: CSRF field (for the presented or the rotated token), then
//! step-up, then the library call. Success is a 303 back to the page with a fixed result
//! code; a refusal re-renders the page with its status and code.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Extension;
use lilith_auth::session::{csrf_for, ct_eq, from_cookie_header, Session};
use lilith_plugin_sms::{A2p, A2pError};

use super::live::{gate, show, wizard, St};

/// CSRF field (for the presented or the rotated token), then step-up, then `act`.
async fn act(
    st: St,
    s: Option<Extension<Session>>,
    h: HeaderMap,
    body: Bytes,
    act: fn(&A2p, &str, &str) -> Result<(), A2pError>,
    done: &'static str,
) -> Response {
    let s = match gate(&st, s) {
        Ok(s) => s,
        Err(r) => return *r,
    };
    let (mut csrf, mut hash) = (String::new(), String::new());
    for (k, v) in form_urlencoded::parse(&body) {
        match &*k {
            "csrf" => csrf = v.into_owned(),
            "plan_hash" => hash = v.into_owned(),
            _ => {}
        }
    }
    let cookie = h.get(header::COOKIE).and_then(|v| v.to_str().ok());
    let presented = cookie.and_then(from_cookie_header).map(csrf_for);
    let csrf_ok = !csrf.is_empty()
        && (presented.is_some_and(|p| ct_eq(&csrf, &p)) || ct_eq(&csrf, &s.csrf()));
    if !csrf_ok {
        return show(&st, &s, &h, StatusCode::FORBIDDEN, Some("csrf"));
    }
    if !s.stepped_up() {
        return show(&st, &s, &h, StatusCode::FORBIDDEN, Some("step_up"));
    }
    match act(&wizard(&st), &hash, &s.user.to_string()) {
        Ok(()) => {
            let to = format!("{}?r={done}", super::PAGE);
            (StatusCode::SEE_OTHER, [(header::LOCATION, to)]).into_response()
        }
        Err(e) => {
            let (code, why) = super::say::refusal(&e);
            show(&st, &s, &h, code, Some(why))
        }
    }
}

pub async fn approve(
    State(st): State<St>,
    s: Option<Extension<Session>>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let f: fn(&A2p, &str, &str) -> Result<(), A2pError> =
        |w, hash, by| w.approve(hash, by).map(drop);
    act(st, s, h, body, f, "approved").await
}

pub async fn run(
    State(st): State<St>,
    s: Option<Extension<Session>>,
    h: HeaderMap,
    body: Bytes,
) -> Response {
    let f: fn(&A2p, &str, &str) -> Result<(), A2pError> =
        |w, hash, by| w.execute(hash, None, by).map(drop);
    act(st, s, h, body, f, "executed").await
}
