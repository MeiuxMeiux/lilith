//! `/p/visits/api/*`. The kernel gate demands a session (and CSRF off GET); handlers add
//! the live permission: reads need `visits.view`, forget and retention need
//! `visits.forget` (owner) and a fresh step-up, and are audited.

use std::sync::Arc;

use axum::extract::{RawQuery, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};

use crate::day;
use crate::tally::Tally;

pub const VIEW: &str = "visits.view";
pub const FORGET: &str = "visits.forget";
/// Default window when `from` is missing: the last 30 days.
const WINDOW: i64 = 29;

/// Host services, read live per request.
pub trait Host: Send + Sync {
    /// The signed-in member id.
    fn who(&self, head: &HeaderMap) -> Option<String>;
    /// Does `member` hold `perm` right now?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// Is this session's step-up fresh?
    fn stepped_up(&self, head: &HeaderMap) -> bool;
}

type St = (Tally, Arc<dyn Host>);

pub fn router(tally: Tally, host: Arc<dyn Host>) -> Router {
    Router::new()
        .route("/api/summary", get(summary))
        .route("/api/pages", get(|s, h, q| top(s, h, q, "path")))
        .route("/api/referrers", get(|s, h, q| top(s, h, q, "ref_host")))
        .route("/api/devices", get(devices))
        .route("/api/forget", post(forget))
        .route("/api/retention", post(retention))
        .with_state((tally, host))
}

/// A refusal: status and a short machine word.
type R<T> = Result<T, (StatusCode, &'static str)>;
const STORE: (StatusCode, &str) = (StatusCode::INTERNAL_SERVER_ERROR, "store");
const BAD_DATE: (StatusCode, &str) = (StatusCode::BAD_REQUEST, "bad_date");

fn out(r: R<Value>) -> Response {
    let (code, body) = match r {
        Ok(v) => (StatusCode::OK, v),
        Err((code, why)) => (code, json!({"ok": false, "error": why})),
    };
    (code, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

fn gate(host: &dyn Host, head: &HeaderMap, perm: &str, step: bool) -> R<String> {
    let who = host
        .who(head)
        .ok_or((StatusCode::UNAUTHORIZED, "sign_in"))?;
    if !host.can(&who, perm) {
        return Err((StatusCode::FORBIDDEN, "forbidden"));
    }
    if step && !host.stepped_up(head) {
        return Err((StatusCode::FORBIDDEN, "step_up"));
    }
    Ok(who)
}

fn arg<'a>(q: &'a Option<String>, key: &str) -> Option<&'a str> {
    let q = q.as_deref()?;
    q.split('&')
        .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
}

/// The caller holds `visits.view`; `from..=to` from the query (`YYYY-MM-DD`): `to`
/// defaults to today, `from` to 30 days before it.
fn view(st: &St, head: &HeaderMap, q: &Option<String>) -> R<(i64, i64)> {
    gate(st.1.as_ref(), head, VIEW, false)?;
    let to = arg(q, "to")
        .map_or(Some(st.0.today()), day::parse)
        .ok_or(BAD_DATE)?;
    let from = arg(q, "from")
        .map_or(Some(to - WINDOW), day::parse)
        .ok_or(BAD_DATE)?;
    Ok((from, to.max(from)))
}

async fn summary(State(st): State<St>, head: HeaderMap, RawQuery(q): RawQuery) -> Response {
    out(view(&st, &head, &q).and_then(|(f, t)| st.0.summary(f, t).map_err(|_| STORE)))
}

async fn top(
    State(st): State<St>,
    head: HeaderMap,
    RawQuery(q): RawQuery,
    col: &'static str,
) -> Response {
    out(view(&st, &head, &q).and_then(|(f, t)| {
        let rows = st.0.top(col, f, t).map_err(|_| STORE)?;
        Ok(json!({ "rows": rows }))
    }))
}

async fn devices(State(st): State<St>, head: HeaderMap, RawQuery(q): RawQuery) -> Response {
    out(view(&st, &head, &q).and_then(|(f, t)| {
        let d = st.0.top("device", f, t).map_err(|_| STORE)?;
        let c = st.0.top("country", f, t).map_err(|_| STORE)?;
        Ok(json!({ "rows": d, "countries": c }))
    }))
}

async fn forget(State((t, h)): State<St>, head: HeaderMap, RawQuery(q): RawQuery) -> Response {
    out(gate(h.as_ref(), &head, FORGET, true).and_then(|who| {
        let before = arg(&q, "before").and_then(day::parse).ok_or(BAD_DATE)?;
        let n = t.forget(&who, before).map_err(|_| STORE)?;
        Ok(json!({ "ok": true, "deleted": n }))
    }))
}

async fn retention(State((t, h)): State<St>, head: HeaderMap, RawQuery(q): RawQuery) -> Response {
    out(gate(h.as_ref(), &head, FORGET, true).and_then(|who| {
        let days = arg(&q, "days").and_then(|d| d.parse::<i64>().ok());
        let days = days.ok_or((StatusCode::BAD_REQUEST, "bad_days"))?;
        let d = t.set_retention(&who, days).map_err(|_| STORE)?;
        Ok(json!({ "ok": true, "retention_days": d }))
    }))
}
