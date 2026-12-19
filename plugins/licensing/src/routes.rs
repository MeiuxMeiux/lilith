//! `/p/licensing/admin/*`. The kernel gate demands a session (and CSRF off GET); a route
//! layer then checks the live permission, and a fresh step-up on writes, before any body
//! is read: a member gets 403, never a 400 or 422 naming fields. The human key appears in
//! the issue answer only.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::admin::{Keys, NewKey};
use crate::Error;

pub const VIEW: &str = "licensing.view";
pub const ISSUE: &str = "licensing.issue";
pub const REVOKE: &str = "licensing.revoke";

/// Host services, all read live per request.
pub trait Host: Send + Sync {
    fn who(&self, head: &HeaderMap) -> Option<String>;
    /// Does `member` hold `perm` right now?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// Is this session's step-up fresh?
    fn stepped_up(&self, head: &HeaderMap) -> bool;
}

/// The member the gate let through.
#[derive(Clone)]
pub(crate) struct Actor(pub(crate) String);

pub(crate) type Gate = (Arc<dyn Host>, &'static str, bool);

pub fn router(keys: Keys, host: Arc<dyn Host>) -> Router {
    let gate = |perm, step| from_fn_with_state::<_, Gate, _>((host.clone(), perm, step), first);
    let view = Router::new()
        .route("/admin/keys", get(list))
        .route("/admin/keys/{id}", get(detail))
        .route("/admin/public-key", get(public))
        .route_layer(gate(VIEW, false));
    let issue = Router::new()
        .route("/admin/keys", post(issue))
        .route_layer(gate(ISSUE, true));
    let revoke = Router::new()
        .route("/admin/keys/{id}/revoke", post(revoke))
        .route_layer(gate(REVOKE, true));
    let clients = crate::routes_clients::router(keys.clients(), host.clone());
    view.merge(issue)
        .merge(revoke)
        .with_state(keys)
        .merge(clients)
}

pub(crate) async fn first(
    State((host, perm, step)): State<Gate>,
    mut req: Request,
    next: Next,
) -> Response {
    let Some(who) = host.who(req.headers()) else {
        return fail(StatusCode::UNAUTHORIZED, "sign_in");
    };
    if !host.can(&who, perm) {
        return fail(StatusCode::FORBIDDEN, "forbidden");
    }
    if step && !host.stepped_up(req.headers()) {
        return fail(StatusCode::FORBIDDEN, "step_up");
    }
    req.extensions_mut().insert(Actor(who));
    next.run(req).await
}

pub(crate) fn no_store(code: StatusCode, body: Value) -> Response {
    (code, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

pub(crate) fn fail(code: StatusCode, why: &str) -> Response {
    no_store(code, json!({"ok": false, "error": why}))
}

fn out(r: Result<Value, Error>) -> Response {
    match r {
        Ok(v) => no_store(StatusCode::OK, v),
        Err(Error::Invalid(m)) => fail(StatusCode::BAD_REQUEST, m),
        Err(Error::UnknownKey) => fail(StatusCode::NOT_FOUND, "not_found"),
        Err(Error::Revoked) => fail(StatusCode::CONFLICT, "revoked"),
        Err(Error::NoSigner) => fail(StatusCode::CONFLICT, "no_signer"),
        Err(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "store"),
    }
}

async fn list(State(keys): State<Keys>) -> Response {
    out(keys.list().map(|k| json!({"keys": k})))
}

async fn detail(State(keys): State<Keys>, Path(id): Path<String>) -> Response {
    out(keys
        .detail(&id)
        .map(|(key, leases)| json!({"key": key, "leases": leases})))
}

async fn public(State(keys): State<Keys>) -> Response {
    out(keys.public_key().map(|p| json!({"public_key": p})))
}

async fn issue(
    State(keys): State<Keys>,
    Extension(Actor(who)): Extension<Actor>,
    body: Bytes,
) -> Response {
    let Ok(new) = serde_json::from_slice::<NewKey>(&body) else {
        return fail(StatusCode::BAD_REQUEST, "body");
    };
    out(keys
        .issue(&who, &new)
        .map(|i| json!({"ok": true, "key_id": i.key_id, "key": i.key.display()})))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Why {
    #[serde(default)]
    reason: String,
}

async fn revoke(
    State(keys): State<Keys>,
    Extension(Actor(who)): Extension<Actor>,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let Ok(why) = serde_json::from_slice::<Why>(&body) else {
        return fail(StatusCode::BAD_REQUEST, "body");
    };
    out(keys
        .revoke(&who, &id, &why.reason)
        .map(|()| json!({"ok": true, "key_id": id})))
}
