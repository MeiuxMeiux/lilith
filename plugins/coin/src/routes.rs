//! `/p/coin`: the public show route and the admin API. The kernel gate demands session +
//! CSRF off the public list; handlers add the live permission and a fresh step-up, and
//! read a body only after both pass.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use lilith_sdk::caps::EgressPort;
use serde::Deserialize;
use serde_json::json;

use crate::repoint::repoint;
use crate::{Coin, Coins, Error};
/// Add or change coins; [`REPOINT`] repoints one.
pub const MANAGE: &str = "coin.manage";
pub const REPOINT: &str = "coin.repoint";

/// Host services, all read live per request.
pub trait Host: Send + Sync {
    fn who(&self, head: &HeaderMap) -> Option<String>;
    /// Does `member` hold `perm` right now?
    fn can(&self, member: &str, perm: &str) -> bool;
    /// Is this session's step-up fresh?
    fn stepped_up(&self, head: &HeaderMap) -> bool;
    /// This plugin's scoped egress port (secret refs swapped, `[egress]` hosts only).
    fn egress(&self) -> &dyn EgressPort;
}

type St = (Coins, Arc<dyn Host>);

pub fn router(svc: Coins, host: Arc<dyn Host>) -> Router {
    Router::new()
        .route("/show/{slug}", get(show))
        .route("/admin", get(overview))
        .route("/admin/coins", post(set))
        .route("/admin/coins/{slug}/repoint", post(point))
        .with_state((svc, host))
}

fn no_store(code: StatusCode, body: serde_json::Value) -> Response {
    (code, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

fn fail(code: StatusCode, why: &str) -> Response {
    no_store(code, json!({"ok": false, "error": why}))
}

fn refuse(e: &Error) -> Response {
    match e {
        Error::Bad(m) => fail(StatusCode::BAD_REQUEST, m),
        Error::Missing => fail(StatusCode::NOT_FOUND, "not_found"),
        Error::ShowOnly => fail(StatusCode::CONFLICT, "show_only"),
        Error::Egress(_) | Error::Status(_) | Error::Shape(_) => {
            fail(StatusCode::BAD_GATEWAY, "provider")
        }
        Error::Store(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "store"),
    }
}

/// The caller when signed in, holding one of `perms`, and (if `step`) freshly stepped up.
fn gate(
    host: &dyn Host,
    head: &HeaderMap,
    perms: &[&str],
    step: bool,
) -> Result<String, Box<Response>> {
    let who = host
        .who(head)
        .ok_or_else(|| Box::new(fail(StatusCode::UNAUTHORIZED, "sign_in")))?;
    if !perms.iter().any(|p| host.can(&who, p)) {
        return Err(Box::new(fail(StatusCode::FORBIDDEN, "forbidden")));
    }
    if step && !host.stepped_up(head) {
        return Err(Box::new(fail(StatusCode::FORBIDDEN, "step_up")));
    }
    Ok(who)
}

async fn show(State((svc, _)): State<St>, Path(slug): Path<String>) -> Response {
    match svc.shown(&slug) {
        Ok(c) => Json(c.public()).into_response(),
        Err(e) => refuse(&e),
    }
}

async fn overview(State((svc, host)): State<St>, head: HeaderMap) -> Response {
    if let Err(r) = gate(host.as_ref(), &head, &[MANAGE, REPOINT], false) {
        return *r;
    }
    let row = |c: Coin| {
        let mut v = c.admin();
        v["has_token"] = json!(c.token.is_some());
        v["history"] = json!(svc.history(&c.slug).unwrap_or_default());
        v
    };
    match svc.list() {
        Ok(all) => no_store(
            StatusCode::OK,
            json!({"coins": all.into_iter().map(row).collect::<Vec<_>>()}),
        ),
        Err(e) => refuse(&e),
    }
}

async fn set(State((svc, host)): State<St>, head: HeaderMap, body: Bytes) -> Response {
    let who = match gate(host.as_ref(), &head, &[MANAGE], true) {
        Ok(w) => w,
        Err(r) => return *r,
    };
    let Ok(coin) = serde_json::from_slice::<Coin>(&body) else {
        return fail(StatusCode::BAD_REQUEST, "body");
    };
    match svc.put(&who, &coin) {
        Ok(c) => no_store(StatusCode::OK, json!({"ok": true, "coin": c.public()})),
        Err(e) => refuse(&e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct To {
    destination: String,
}

async fn point(
    State((svc, host)): State<St>,
    Path(slug): Path<String>,
    head: HeaderMap,
    body: Bytes,
) -> Response {
    let who = match gate(host.as_ref(), &head, &[REPOINT], true) {
        Ok(w) => w,
        Err(r) => return *r,
    };
    let Ok(to) = serde_json::from_slice::<To>(&body) else {
        return fail(StatusCode::BAD_REQUEST, "body");
    };
    match repoint(&svc, host.egress(), &who, &slug, &to.destination).await {
        Ok(r) => no_store(
            StatusCode::OK,
            json!({"ok": true, "old": r.old, "destination": r.destination}),
        ),
        Err(e) => refuse(&e),
    }
}
