//! BETA-REL-01b admin API over the releases shelf. Signed in, `releases.manage` read live
//! per request (no agent-token scope), CSRF on writes, each write a kernel audit event
//! `releases.<what>`. Plugin disabled = 404 `releases_off`. Nothing deletes.
//! - GET  /admin/api/releases -> {channels: {beta|stable: {current, releases, history}}, codes}
//! - POST .../publish {channel, version, notes?, targets: [{os, arch, path, file_name?}]} (step-up; [`super::writes`])
//! - POST .../point {channel, id} (step-up), POST .../rollback {channel} (step-up)
//! - POST .../codes {label} (step-up), POST .../codes/{fp}/revoke ([`super::codes`])

use std::path::PathBuf;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use lilith_auth::session::http::{Refusal, RequireSession};
use lilith_auth::session::Session;
use lilith_plugin_releases::model::CHANNELS;
use lilith_plugin_releases::{Error, LocalFiles, Shelf};
use serde_json::{json, Value};

use super::{codes, wired, writes, ID, MANAGE};
use crate::audit::append_on;
use crate::perms::role_with;
use crate::state::{err, internal, json as reply, AppState};

#[derive(Clone)]
pub(super) struct St {
    pub app: AppState,
    pub shelf: Shelf,
    pub files: LocalFiles,
    pub inbox: PathBuf,
}

pub fn routes(b: &crate::Booted) -> Router {
    let data = b.loaded.data.root();
    let st = St {
        app: b.state.clone(),
        shelf: wired::shelf(&b.state.store),
        files: wired::files(data),
        inbox: wired::inbox(data),
    };
    let base = "/admin/api/releases";
    Router::new()
        .route(base, get(list))
        .route(&format!("{base}/publish"), post(writes::publish))
        .route(&format!("{base}/point"), post(writes::point))
        .route(&format!("{base}/rollback"), post(writes::rollback))
        .route(&format!("{base}/codes"), post(codes::mint))
        .route(&format!("{base}/codes/{{fp}}/revoke"), post(codes::revoke))
        .with_state(st)
}

/// `Ok` when releases is on, `s` holds `releases.manage` now and, if `step`, stepped up
/// in the last 5 minutes; else the response to send.
pub(super) fn gate(st: &St, s: &Session, step: bool) -> Result<(), Box<Response>> {
    if !st.app.plugins.is_enabled(ID).unwrap_or(false) {
        return Err(Box::new(err(StatusCode::NOT_FOUND, "releases_off")));
    }
    role_with(&st.app, s.user, MANAGE)?;
    if step && !s.stepped_up() {
        return Err(Box::new(Refusal::StepUp.into_response()));
    }
    Ok(())
}

/// Append `releases.<what>` on `target` with `data`, then answer `ok`.
pub(super) fn audited(
    st: &St,
    s: &Session,
    what: &str,
    target: &str,
    data: Value,
    ok: Value,
) -> Response {
    let (u, action) = (s.user.to_string(), format!("releases.{what}"));
    match st
        .app
        .store
        .write(|c| append_on(c, &u, &action, target, &data.to_string()))
    {
        Ok(_) => reply(StatusCode::OK, ok),
        Err(e) => internal(e),
    }
}

/// A shelf error as the API answers it.
pub(super) fn refuse(e: &Error) -> Response {
    match e {
        Error::Bad(what) => err(StatusCode::UNPROCESSABLE_ENTITY, what),
        Error::Exists => err(StatusCode::CONFLICT, "exists"),
        Error::NoRelease => err(StatusCode::NOT_FOUND, "no_release"),
        Error::Saturated(_) => err(StatusCode::TOO_MANY_REQUESTS, "saturated"),
        Error::Store(e) => internal(e),
    }
}

async fn list(State(st): State<St>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = gate(&st, &s, false) {
        return *r;
    }
    let mut channels = serde_json::Map::new();
    for ch in CHANNELS {
        let one = (
            st.shelf.current(ch),
            st.shelf.list(ch),
            st.shelf.history(ch),
        );
        let (Ok(current), Ok(releases), Ok(history)) = one else {
            return internal("releases read");
        };
        let history: Vec<Value> = history
            .into_iter()
            .map(|(id, why, by)| json!({ "id": id, "why": why, "by": by }))
            .collect();
        let v = json!({ "current": current, "releases": releases, "history": history });
        channels.insert((*ch).to_string(), v);
    }
    match st.shelf.codes() {
        Ok(codes) => reply(
            StatusCode::OK,
            json!({ "channels": channels, "codes": codes }),
        ),
        Err(e) => refuse(&e),
    }
}
