//! `/p/curtain`: the public preview door and the owner-only admin API. The kernel gate
//! demands session + CSRF off the public list; handlers add the live `curtain.manage`.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::json;

use crate::gate::set_cookie;
use crate::{Curtain, Error};

/// The permission behind every admin route (owner only by default).
pub const MANAGE: &str = "curtain.manage";

/// Host services: who is calling and what they hold, both read live.
pub trait Host: Send + Sync {
    /// The signed-in member's id, `None` without a live session.
    fn who(&self, head: &HeaderMap) -> Option<String>;
    /// Does `member` hold `perm` right now?
    fn can(&self, member: &str, perm: &str) -> bool;
}

type St = (Curtain, Arc<dyn Host>);

/// The wired routes (the plugin adds `/ping`).
pub fn router(svc: Curtain, host: Arc<dyn Host>) -> axum::Router {
    Router::new()
        .route("/enter/{token}", get(enter))
        .route("/admin", get(overview))
        .route("/admin/switch", post(switch))
        .route("/admin/links", post(mint))
        .route("/admin/links/{id}/revoke", post(revoke))
        .with_state((svc, host))
}

const PRIVATE: [(header::HeaderName, &str); 2] = [
    (header::CACHE_CONTROL, "no-store"),
    (header::REFERRER_POLICY, "no-referrer"),
];

async fn enter(State((svc, _)): State<St>, Path(token): Path<String>) -> Response {
    match svc.enter(&token) {
        Some(left) => (
            StatusCode::SEE_OTHER,
            PRIVATE,
            [
                (header::LOCATION, "/".to_string()),
                (header::SET_COOKIE, set_cookie(&token, left)),
            ],
        )
            .into_response(),
        None => (StatusCode::NOT_FOUND, PRIVATE, "link not valid").into_response(),
    }
}

type Guarded<T> = Result<(String, T), Box<Response>>;

/// Caller id + JSON body, parsed only after the [`MANAGE`] check (no shape leaks).
fn guarded<T: DeserializeOwned>(h: &Arc<dyn Host>, head: &HeaderMap, raw: &Bytes) -> Guarded<T> {
    let actor = owner(h, head).map_err(|c| Box::new(c.into_response()))?;
    let b = serde_json::from_slice(raw).map_err(|_| Box::new(fail(&Error::Bad("bad_json"))))?;
    Ok((actor, b))
}

/// The caller's id when they hold [`MANAGE`]; else the refusal to send.
fn owner(host: &Arc<dyn Host>, head: &HeaderMap) -> Result<String, StatusCode> {
    match host.who(head) {
        Some(id) if host.can(&id, MANAGE) => Ok(id),
        Some(_) => Err(StatusCode::FORBIDDEN),
        None => Err(StatusCode::UNAUTHORIZED),
    }
}

fn fail(e: &Error) -> Response {
    match e {
        Error::Bad(why) => (StatusCode::BAD_REQUEST, Json(json!({ "error": why }))).into_response(),
        Error::Store(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn overview(State((svc, host)): State<St>, head: HeaderMap) -> Response {
    if let Err(r) = owner(&host, &head) {
        return r.into_response();
    }
    match svc.state().and_then(|s| Ok((s, svc.links()?))) {
        Ok((s, links)) => (PRIVATE, Json(json!({ "state": s, "links": links }))).into_response(),
        Err(e) => fail(&e),
    }
}

#[derive(Deserialize)]
struct Switch {
    on: bool,
    teaser: Option<String>,
}

async fn switch(State((svc, host)): State<St>, head: HeaderMap, raw: Bytes) -> Response {
    let (actor, b) = match guarded::<Switch>(&host, &head, &raw) {
        Ok(x) => x,
        Err(r) => return *r,
    };
    match svc.set(&actor, b.on, b.teaser.as_deref()) {
        Ok(s) => Json(json!({ "state": s })).into_response(),
        Err(e) => fail(&e),
    }
}

#[derive(Deserialize)]
struct Mint {
    label: String,
    hours: i64,
}

async fn mint(State((svc, host)): State<St>, head: HeaderMap, raw: Bytes) -> Response {
    let (actor, b) = match guarded::<Mint>(&host, &head, &raw) {
        Ok(x) => x,
        Err(r) => return *r,
    };
    match svc.mint(&actor, &b.label, b.hours.saturating_mul(3_600_000)) {
        // The token leaves here once, inside the door path; it is never stored or shown again.
        Ok((link, token)) => {
            let path = format!("/p/curtain/enter/{token}");
            (PRIVATE, Json(json!({ "link": link, "path": path }))).into_response()
        }
        Err(e) => fail(&e),
    }
}

async fn revoke(
    State((svc, host)): State<St>,
    head: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let actor = match owner(&host, &head) {
        Ok(a) => a,
        Err(r) => return r.into_response(),
    };
    match svc.revoke(&actor, &id) {
        Ok(true) => Json(json!({ "revoked": id })).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => fail(&e),
    }
}
