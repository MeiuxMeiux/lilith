//! The admin gate shared by the admin routes: a live session (401), then `sms.manage`
//! read live from RBAC and, on writes, the CSRF token (403); a fresh step-up where the
//! route asks for one (403 `step_up`); a capped JSON body; the page query; and the
//! one-transaction commit of a change with its audit row.

use axum::body::to_bytes;
use axum::extract::Request;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_store::{AuditEvent, Conn};
use serde::de::DeserializeOwned;
use serde_json::json;

use crate::web::{error, js, St};
use crate::web_host::{Caller, MANAGE_PERM};

/// Largest admin body.
pub const MAX_BODY: usize = 4 * 1024;

/// A refusal is the response to send (boxed: responses are large).
pub(crate) type Out<T> = Result<T, Box<Response>>;

fn boxed(r: Response) -> Box<Response> {
    Box::new(r)
}

/// What a route needs beyond `sms.manage`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Need {
    Read,
    Write,
    StepUp,
}

/// The staff gate.
pub(crate) fn staff(s: &St, head: &HeaderMap, need: Need) -> Out<Caller> {
    let who = s.caller(head).map_err(|c| boxed(c.into_response()))?;
    let csrf_bad = need != Need::Read && !who.csrf_ok;
    if csrf_bad || !s.host.can(&who.id, MANAGE_PERM) {
        return Err(boxed(StatusCode::FORBIDDEN.into_response()));
    }
    if need == Need::StepUp && !who.stepped_up {
        return Err(boxed(error(StatusCode::FORBIDDEN, "step_up")));
    }
    Ok(who)
}

/// Gate, then decode the JSON body.
pub(crate) async fn admit<T: DeserializeOwned>(
    s: &St,
    req: Request,
    need: Need,
) -> Out<(Caller, T)> {
    admit_max(s, req, need, MAX_BODY).await
}

/// [`admit`] with a route's own body cap (the A2P campaign form is larger).
pub(crate) async fn admit_max<T: DeserializeOwned>(
    s: &St,
    req: Request,
    need: Need,
    max: usize,
) -> Out<(Caller, T)> {
    let who = staff(s, req.headers(), need)?;
    let Ok(body) = to_bytes(req.into_body(), max).await else {
        return Err(boxed(error(StatusCode::PAYLOAD_TOO_LARGE, "too_large")));
    };
    let v = serde_json::from_slice(&body)
        .map_err(|_| boxed(error(StatusCode::BAD_REQUEST, "sms.bad_body")))?;
    Ok((who, v))
}

/// `?page=N` (0-based, capped); anything else is page 0.
pub(crate) fn page(query: Option<&str>) -> u32 {
    let q = query.unwrap_or("");
    form_urlencoded::parse(q.as_bytes())
        .find(|(k, _)| k == "page")
        .and_then(|(_, v)| v.parse::<u32>().ok())
        .map_or(0, |p| p.min(10_000))
}

/// Milliseconds now as a SQL integer.
pub(crate) fn now(s: &St) -> i64 {
    i64::try_from((s.clock)()).unwrap_or(i64::MAX)
}

/// Run `change` and its audit row `(actor, action, target, detail)` in one write
/// transaction; either both land or neither does.
pub(crate) fn commit(
    s: &St,
    ev: (&str, &str, &str, &str),
    change: impl FnOnce(&Conn<'_>) -> lilith_store::Result<()>,
) -> Response {
    let (actor, action, target, detail) = ev;
    let ev = AuditEvent {
        actor: actor.into(),
        action: action.into(),
        target: target.into(),
        data: detail.into(),
    };
    let r = s.store.write_audited(|t| {
        change(t)?;
        Ok(((), Some(ev)))
    });
    match r {
        Ok(()) => js(StatusCode::OK, &json!({ "ok": true })),
        Err(_) => error(StatusCode::INTERNAL_SERVER_ERROR, "sms.failed"),
    }
}
