//! Desk routes, mounted by the kernel gate under `/p/desk` (disabled = 404, rows kept).
//! Every route but the draft link needs a live session (401); writes also need the
//! CSRF token (403); each action checks its `desk.*` permission live (403). JSON in
//! and out; errors are `{"error": ..}` with the typed error's status, and a lock
//! conflict (409) also names `holder` and `expires_at`.
//! - `GET /stories?state=..` rows, `GET /stories/{id}` (both carry `lock` or null), checklist
//! - `POST /stories` `{kind, headline}` (pitch), `POST /stories/{id}/edit` (draft fields)
//! - `POST /stories/{id}/act/{action}` `{note?}`, `POST /stories/{id}/lock|unlock`
//! - `POST /stories/{id}/links` `{ttl_ms?}`, `POST /links/{id}/rotate|revoke`
//! - `GET /draft/{token}`: the story behind a live draft link (public, read-only)

use std::sync::Arc;

use axum::extract::{Path, State as Ax};
use axum::http::{header, HeaderMap, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Serialize;
use serde_json::json;

use crate::desk::Desk;
use crate::error::Error;
use crate::model::State;

/// Who is calling, resolved by the host from the request head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: String,
    pub csrf_ok: bool,
}

/// Host session port: the signed-in member and whether the CSRF token matched.
/// Permissions are answered by [`crate::Ports::can`], live on every call.
pub trait Gate: Send + Sync {
    fn who(&self, head: &HeaderMap) -> Option<Caller>;
}

#[derive(Clone)]
pub(crate) struct St {
    pub desk: Desk,
    pub gate: Arc<dyn Gate>,
}

pub(crate) fn js(code: StatusCode, v: &serde_json::Value) -> Response {
    let h = [
        (header::CONTENT_TYPE, "application/json"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (code, h, v.to_string()).into_response()
}

pub(crate) fn fail(e: &Error) -> Response {
    let mut body = json!({ "error": e.to_string() });
    match e {
        Error::Locked { holder, expires_at } => {
            body["holder"] = json!(holder);
            body["expires_at"] = json!(expires_at);
        }
        Error::Checklist(c) => body["checks"] = json!(c),
        _ => {}
    }
    js(e.status(), &body)
}

pub(crate) fn reply<T: Serialize>(r: crate::error::Result<T>) -> Response {
    match r {
        Ok(v) => js(StatusCode::OK, &json!(v)),
        Err(e) => fail(&e),
    }
}

/// The caller (401 without a session; 403 on a write without CSRF).
pub(crate) fn caller(s: &St, head: &HeaderMap, write: bool) -> Result<String, Box<Response>> {
    let Some(c) = s.gate.who(head) else {
        return Err(Box::new(StatusCode::UNAUTHORIZED.into_response()));
    };
    if write && !c.csrf_ok {
        return Err(Box::new(StatusCode::FORBIDDEN.into_response()));
    }
    Ok(c.id)
}

pub(crate) fn id_ok(id: &str) -> bool {
    (1..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

async fn list(Ax(s): Ax<St>, head: HeaderMap, uri: Uri) -> Response {
    let who = match caller(&s, &head, false) {
        Ok(w) => w,
        Err(r) => return *r,
    };
    let q = uri.query().unwrap_or("");
    let st = q
        .split('&')
        .find_map(|kv| kv.strip_prefix("state="))
        .unwrap_or("pending");
    match st.parse::<State>() {
        Ok(st) => reply(s.desk.rows(&who, st)),
        Err(e) => fail(&Error::Bad(e)),
    }
}

async fn one(Ax(s): Ax<St>, Path(id): Path<String>, head: HeaderMap) -> Response {
    if !id_ok(&id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match caller(&s, &head, false) {
        Ok(who) => reply(s.desk.view(&who, &id)),
        Err(r) => *r,
    }
}

async fn checks(Ax(s): Ax<St>, Path(id): Path<String>, head: HeaderMap) -> Response {
    if !id_ok(&id) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match caller(&s, &head, false) {
        Ok(who) => reply(s.desk.checklist(&who, &id)),
        Err(r) => *r,
    }
}

async fn draft(Ax(s): Ax<St>, Path(token): Path<String>) -> Response {
    reply(s.desk.open_link(&token))
}

/// The desk routes over `desk` with the host's `gate`.
pub fn router(desk: Desk, gate: Arc<dyn Gate>) -> Router {
    use crate::web_act as a;
    Router::new()
        .route("/stories", get(list).post(a::pitch))
        .route("/stories/{id}", get(one))
        .route("/stories/{id}/checklist", get(checks))
        .route("/stories/{id}/edit", post(a::edit))
        .route("/stories/{id}/act/{action}", post(a::act))
        .route("/stories/{id}/lock", post(a::lock))
        .route("/stories/{id}/unlock", post(a::unlock))
        .route("/stories/{id}/links", post(a::mint))
        .route("/links/{id}/{op}", post(a::link_op))
        .route("/draft/{token}", get(draft))
        .with_state(St { desk, gate })
}
