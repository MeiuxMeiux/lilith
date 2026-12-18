//! The admin gate shared by the admin routes: session (401), CSRF + `credits.grant`
//! read live (403), a capped JSON body, the target checks, and the one-transaction
//! commit of a change with its audit row.

use axum::body::to_bytes;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use lilith_store::AuditEvent;
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::web::{error, failed, js, St};
use crate::web_host::{Caller, GRANT_PERM};
use crate::{CreditError, Holder};

/// Largest admin body, longest reason and most units one grant may carry.
pub const MAX_BODY: usize = 4 * 1024;
pub const MAX_REASON: usize = 200;
pub const MAX_UNITS: u64 = 1_000_000;

/// A refusal is the response to send (boxed: responses are large).
pub(crate) type Out<T> = Result<T, Box<Response>>;

/// Gate, then decode the JSON body. `Err` is the response to send.
pub(crate) async fn admit<T: DeserializeOwned>(s: &St, req: Request) -> Out<(Caller, T)> {
    let who = s
        .caller(req.headers())
        .map_err(|c| Box::new(c.into_response()))?;
    if !who.csrf_ok || !s.host.can(&who.id, GRANT_PERM) {
        return Err(Box::new(StatusCode::FORBIDDEN.into_response()));
    }
    let Ok(body) = to_bytes(req.into_body(), MAX_BODY).await else {
        return Err(Box::new(error(StatusCode::PAYLOAD_TOO_LARGE, "too_large")));
    };
    let v = serde_json::from_slice(&body)
        .map_err(|_| Box::new(error(StatusCode::BAD_REQUEST, "credits.bad_body")))?;
    Ok((who, v))
}

/// The target member, a sane reason and an expiry in the future (if any).
pub(crate) fn check(s: &St, member: &str, reason: &str, exp: Option<u64>) -> Out<Holder> {
    let bad = |code| Err(Box::new(error(StatusCode::UNPROCESSABLE_ENTITY, code)));
    if reason.trim().is_empty() || reason.chars().count() > MAX_REASON {
        return bad("credits.reason");
    }
    let now = s.live().now().map_err(|e| Box::new(failed(&e)))?;
    if exp.is_some_and(|e| i64::try_from(e).is_ok_and(|e| e <= now)) {
        return bad("credits.expired");
    }
    match Holder::member(member) {
        Ok(h) if s.host.is_member(member) => Ok(h),
        _ => Err(Box::new(error(StatusCode::NOT_FOUND, "credits.no_member"))),
    }
}

/// Run `change` and its audit row (the host sink) in one write transaction.
pub(crate) fn commit(
    s: &St,
    ev: (&str, &str, &str, String),
    change: impl FnOnce(&lilith_store::Conn<'_>) -> lilith_store::Result<()>,
) -> Response {
    let (actor, action, target, data) = ev;
    let ev = AuditEvent {
        actor: actor.into(),
        action: action.into(),
        target: target.into(),
        data,
    };
    let r = s.credits.store.write_audited(|t| {
        change(t)?;
        Ok(((), Some(ev)))
    });
    match r {
        Ok(()) => js(StatusCode::OK, &json!({ "ok": true })),
        Err(e) => failed(&CreditError::Store(e)),
    }
}
