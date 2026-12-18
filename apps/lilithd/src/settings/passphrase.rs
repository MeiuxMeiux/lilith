//! W3-02b2: the owner's runtime switch for the Hecate passphrase fallback.
//! - GET /admin/api/settings/passphrase -> `{passphrase: bool}` (perm [`PERM`])
//! - PUT /admin/api/settings/passphrase `{passphrase: bool}` (same perm, CSRF, step-up)
//!
//! Stored as a revision row (key [`KEY`], insert only) and read live on every request, so
//! a flip takes effect at once. Off refuses set and sign-in; nothing is deleted.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use lilith_auth::hecate::Policy;
use lilith_auth::session::http::{CsrfGuard, RequireSession, RequireStepUp};
use serde::Deserialize;
use serde_json::{json, Value};

use super::db;
use crate::audit::append_on;
use crate::perms::role_with;
use crate::state::{internal, json, AppState};

/// Revision key (a colon never appears in a plugin id, so no plugin can claim it).
pub const KEY: &str = "core:passphrase";
const PATH: &str = "/admin/api/settings/passphrase";
/// Core perm (rbac v4) with no default grant: the owner's `*` holds it.
pub const PERM: &str = "settings.passphrase";

pub fn routes() -> Router<AppState> {
    Router::new().route(PATH, get(read).put(save))
}

/// The live policy: shipped defaults with the newest saved switch (default on).
pub fn policy(st: &AppState) -> lilith_store::Result<Policy> {
    let row = st.store.read(|c| db::latest(c, KEY))?;
    let on = row
        .and_then(|r| serde_json::from_str::<Value>(&r.0).ok())
        .and_then(|v| v.get("passphrase").and_then(Value::as_bool))
        .unwrap_or(true);
    Ok(Policy {
        passphrase: on,
        ..Policy::default()
    })
}

async fn read(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    match policy(&st) {
        Ok(p) => json(StatusCode::OK, json!({ "passphrase": p.passphrase })),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
struct Switch {
    passphrase: bool,
}

async fn save(
    State(st): State<AppState>,
    _c: CsrfGuard,
    RequireStepUp(s): RequireStepUp,
    Json(b): Json<Switch>,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let body = json!({ "passphrase": b.passphrase }).to_string();
    let by = s.user.to_string();
    let saved = st.store.write(|c| {
        let rev = db::insert(c, KEY, &body, &by)?;
        append_on(c, &by, "settings.passphrase", KEY, &body)?;
        Ok(rev)
    });
    match saved {
        Ok(rev) => json(
            StatusCode::OK,
            json!({ "ok": true, "rev": rev, "passphrase": b.passphrase }),
        ),
        Err(e) => internal(e),
    }
}
