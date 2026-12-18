//! Downloads admin API, all under settings.edit, checked live. W6-02b: GET/PUT
//! `/admin/api/downloads` `{rollout}`. BETA-REL-01a: per allowlisted channel,
//! GET `/admin/api/downloads/releases/{channel}` (history, newest first, sha256 only, not
//! the bytes), POST it `{manifest, sig}` to publish, POST `.../rollback` `{to?}` to serve an
//! EARLIER publish again. Writes need CSRF + step-up, refuse agent tokens, are audited;
//! publish needs release keys ([`check::keys`], else 409) and a verifying signature.

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::Response;
use axum::Json;
use lilith_auth::session::http::{CsrfGuard, RequireSession, RequireStepUp};
use serde::Deserialize;
use serde_json::json;

use super::{check, on, releases, switch, CHANNEL, CHANNELS, PERM};
use crate::perms::role_with;
use crate::state::{err, internal, AppState};

pub async fn read(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    crate::state::json(
        StatusCode::OK,
        json!({ "rollout": on(&st), "channel": CHANNEL }),
    )
}

#[derive(Debug, Deserialize)]
pub struct Flip {
    rollout: bool,
}

pub async fn flip(
    State(st): State<AppState>,
    h: HeaderMap,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Flip>,
) -> Response {
    if h.contains_key(header::AUTHORIZATION) {
        return err(StatusCode::FORBIDDEN, "agent_forbidden");
    }
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let by = s.user.to_string();
    match st.store.write(|c| switch::set(c, b.rollout, &by)) {
        Ok(rev) => crate::state::json(StatusCode::OK, json!({ "rollout": b.rollout, "rev": rev })),
        Err(e) => internal(e),
    }
}

fn view(r: &releases::Rev) -> serde_json::Value {
    json!({
        "rev": r.rev, "of": r.of, "version": r.version, "sha256": releases::sha(&r.manifest),
        "saved_ms": r.saved_ms, "saved_by": r.saved_by, "rollback": r.rev != r.of,
    })
}

pub async fn history(
    State(st): State<AppState>,
    Path(channel): Path<String>,
    RequireSession(s): RequireSession,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    if !CHANNELS.contains(&channel.as_str()) {
        return err(StatusCode::NOT_FOUND, "channel");
    }
    match st.store.read(|c| releases::history(c, &channel)) {
        Ok(all) => {
            let revs: Vec<_> = all.iter().map(view).collect();
            crate::state::json(StatusCode::OK, json!({ "channel": channel, "revs": revs }))
        }
        Err(e) => internal(e),
    }
}

/// Shared gate for the two writes: agent token, live perm, known channel.
fn gate(st: &AppState, h: &HeaderMap, user: lilith_store::Ulid, ch: &str) -> Option<Response> {
    if h.contains_key(header::AUTHORIZATION) {
        return Some(err(StatusCode::FORBIDDEN, "agent_forbidden"));
    }
    if let Err(r) = role_with(st, user, PERM) {
        return Some(*r);
    }
    (!CHANNELS.contains(&ch)).then(|| err(StatusCode::NOT_FOUND, "channel"))
}

#[derive(Debug, Deserialize)]
pub struct Publish {
    manifest: String,
    sig: String,
}

pub async fn publish(
    State(st): State<AppState>,
    Path(channel): Path<String>,
    h: HeaderMap,
    RequireStepUp(s): RequireStepUp,
    _c: CsrfGuard,
    Json(b): Json<Publish>,
) -> Response {
    if let Some(r) = gate(&st, &h, s.user, &channel) {
        return r;
    }
    let keys = check::keys(&st.data);
    if keys.is_empty() {
        return err(StatusCode::CONFLICT, "no_release_keys");
    }
    let version = match check::manifest(&channel, &b.manifest, &b.sig, &keys) {
        Ok(v) => v,
        Err(why) => return err(StatusCode::UNPROCESSABLE_ENTITY, why),
    };
    let (by, m) = (
        s.user.to_string(),
        (version.as_str(), b.manifest.as_str(), b.sig.trim()),
    );
    match st.store.write(|c| releases::publish(c, &channel, m, &by)) {
        Ok(r) => crate::state::json(StatusCode::OK, view(&r)),
        Err(e) => internal(e),
    }
}

#[derive(Debug, Deserialize)]
pub struct Back {
    to: Option<i64>,
}

pub async fn rollback(
    State(st): State<AppState>,
    Path(channel): Path<String>,
    h: HeaderMap,
    RequireStepUp(s): RequireStepUp,
    _c: CsrfGuard,
    Json(b): Json<Back>,
) -> Response {
    if let Some(r) = gate(&st, &h, s.user, &channel) {
        return r;
    }
    let (by, to) = (s.user.to_string(), b.to);
    match st.store.write(|c| releases::rollback(c, &channel, to, &by)) {
        Ok(Some(r)) => crate::state::json(StatusCode::OK, view(&r)),
        Ok(None) => err(StatusCode::CONFLICT, "nothing_to_roll_back_to"),
        Err(e) => internal(e),
    }
}
