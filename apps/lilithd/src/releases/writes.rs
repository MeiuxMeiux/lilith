//! BETA-REL-01b channel writes (CSRF + step-up; each audited `releases.<what>`):
//! - publish: [`super::stage`] resolves, hashes, validates and copies the targets in, then
//!   it is stored as a NEW frozen manifest the channel points at.
//! - point: the channel's pointer moves to one of its manifests (append-only log).
//! - rollback: the pointer moves to the manifest published before the current one.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_plugin_releases::Release;
use serde::Deserialize;
use serde_json::json;

use super::admin::{audited, gate, refuse, St};
use super::stage::{stage, Publish};
use crate::state::{err, internal};

const BAD: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Point {
    channel: String,
    id: i64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Channel {
    channel: String,
}

/// The audit target and data for a pointer move to `r`.
fn moved(st: &St, s: &lilith_auth::session::Session, what: &str, r: &Release) -> Response {
    let target = format!("{}/{}", r.channel, r.version);
    let data = json!({ "channel": r.channel, "version": r.version, "id": r.id });
    audited(
        st,
        s,
        what,
        &target,
        data,
        json!({ "id": r.id, "version": r.version }),
    )
}

pub(super) async fn publish(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Publish>,
) -> Response {
    if let Err(r) = gate(&st, &s, true) {
        return *r;
    }
    let st2 = st.clone();
    let staged = match tokio::task::spawn_blocking(move || stage(&st2, b)).await {
        Ok(Ok(r)) => r,
        Ok(Err(w)) => return err(BAD, w),
        Err(e) => return internal(e),
    };
    match st.shelf.publish(&staged, &s.user.to_string()) {
        Ok(r) => moved(&st, &s, "publish", &r),
        Err(e) => refuse(&e),
    }
}

pub(super) async fn point(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Point>,
) -> Response {
    if let Err(r) = gate(&st, &s, true) {
        return *r;
    }
    match st.shelf.point(&b.channel, b.id, &s.user.to_string()) {
        Ok(r) => moved(&st, &s, "point", &r),
        Err(e) => refuse(&e),
    }
}

pub(super) async fn rollback(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Channel>,
) -> Response {
    if let Err(r) = gate(&st, &s, true) {
        return *r;
    }
    match st.shelf.rollback(&b.channel, &s.user.to_string()) {
        Ok(r) => moved(&st, &s, "rollback", &r),
        Err(e) => refuse(&e),
    }
}
