//! Gates shared by the routes: a capped JSON body, the staff gate (session 401; CSRF,
//! permission read live and, for money, a fresh step-up: 403), the cart owner (session
//! or guest cookie) and the one-transaction commit of a staff change with its audit row
//! (through the host's audit sink on the walled store handle).

use axum::body::to_bytes;
use axum::extract::Request;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_store::{AuditEvent, Conn};
use serde::de::DeserializeOwned;
use serde_json::{json, Value};

use crate::atomic::atomic_audited;
use crate::error::{refuse, Tx};
use crate::web::{error, failed, js, St};
use crate::web_host::Caller;
use crate::{Owner, MIN_GUEST_TOKEN};

/// Largest JSON body any commerce route reads.
pub const MAX_BODY: usize = 8 * 1024;
/// The guest cart cookie (random token; only its hash is stored).
pub const CART_COOKIE: &str = "__Host-li_cart";

/// A refusal is the response to send (boxed: responses are large).
pub(crate) type Out<T> = Result<T, Box<Response>>;

pub(crate) fn boxed(r: Response) -> Box<Response> {
    Box::new(r)
}

/// Decode a capped JSON body.
pub(crate) async fn body<T: DeserializeOwned>(req: Request) -> Out<T> {
    let Ok(b) = to_bytes(req.into_body(), MAX_BODY).await else {
        return Err(boxed(error(StatusCode::PAYLOAD_TOO_LARGE, "too_large")));
    };
    serde_json::from_slice(&b)
        .map_err(|_| boxed(error(StatusCode::BAD_REQUEST, "commerce.bad_body")))
}

/// The staff gate for `perm`, plus a fresh step-up when `money`; then the body.
pub(crate) async fn admit<T: DeserializeOwned>(
    s: &St,
    req: Request,
    perm: &str,
    money: bool,
) -> Out<(Caller, T)> {
    let who = s.caller(req.headers())?;
    if !who.csrf_ok || !s.host.can(&who.id, perm) {
        return Err(boxed(StatusCode::FORBIDDEN.into_response()));
    }
    if money && !who.stepped_up {
        return Err(boxed(error(StatusCode::FORBIDDEN, "step_up")));
    }
    Ok((who, body(req).await?))
}

/// The guest token in the cart cookie, if it looks like one of ours.
pub(crate) fn guest_token(head: &HeaderMap) -> Option<String> {
    let raw = head.get(header::COOKIE)?.to_str().ok()?;
    raw.split(';').find_map(|kv| {
        let (k, v) = kv.trim().split_once('=')?;
        let ok = k == CART_COOKIE
            && v.len() >= MIN_GUEST_TOKEN
            && v.len() <= 128
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        ok.then(|| v.to_owned())
    })
}

/// The cart owner: the signed-in member, else the guest cookie. `mint` makes a new
/// guest token when there is none (returned so the caller can set the cookie).
pub(crate) fn owner(s: &St, head: &HeaderMap, mint: bool) -> Out<(Owner, Option<String>)> {
    if let Some(who) = s.host.who(head) {
        return Ok((Owner::Member(who.id), None));
    }
    if let Some(t) = guest_token(head) {
        return Ok((Owner::Guest(t), None));
    }
    if !mint {
        return Err(boxed(error(StatusCode::NOT_FOUND, "commerce.no_cart")));
    }
    let Some(t) = s.host.token() else {
        return Err(boxed(StatusCode::INTERNAL_SERVER_ERROR.into_response()));
    };
    Ok((Owner::Guest(t.clone()), Some(t)))
}

/// A `Set-Cookie` value for a new guest cart token.
pub(crate) fn cart_cookie(token: &str) -> String {
    format!("{CART_COOKIE}={token}; Path=/; Secure; HttpOnly; SameSite=Lax; Max-Age=604800")
}

/// Run `change` and its audit row `(action, target, data)` in one write transaction;
/// any refusal rolls both back. Answers `{"ok": true, ...change's value}`.
pub(crate) fn commit(
    s: &St,
    who: &Caller,
    ev: (&str, String, String),
    change: impl FnOnce(&Conn<'_>) -> Tx<Value>,
) -> Response {
    let (action, target, data) = ev;
    let ev = AuditEvent {
        actor: who.id.clone(),
        action: action.to_owned(),
        target,
        data,
    };
    let r = atomic_audited(&s.shop.store, ev, |t| Ok(Ok(refuse!(change(t)?))));
    match r {
        Ok(v) => js(StatusCode::OK, &json!({ "ok": true, "result": v })),
        Err(e) => failed(&e),
    }
}
