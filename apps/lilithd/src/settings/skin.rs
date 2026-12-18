//! W3-07b skin settings (settings.edit, checked live; no step-up): saved as NEW revision
//! rows under [`KEY`] in the settings revisions table, never overwritten.
//! - GET /admin/api/skin/settings -> `{settings, packs, rev}`
//! - PUT /admin/api/skin/settings `{default: {pack}|{seeds}, mode_default, user_choice}` (CSRF)
//! - POST /admin/api/skin/derive `{seeds}` (CSRF) -> `{dark, light}` tokens + nudges, unsaved
//!
//! Types + the live read are in `crate::skin::settings`. A seed set is run through `lilith_skin::derive` for both modes at AA before it is saved.

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_skin::Derived;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::perms::role_with;
pub use crate::skin::settings::{current, Base, OnOff, SkinSettings, KEY};
use crate::skin::{self, css};
use crate::state::{err, internal, json, AppState};

/// The permission that edits skin settings (owner and admin hold it).
pub const PERM: &str = "settings.edit";

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/admin/api/skin/settings", get(read).put(save))
        .route("/admin/api/skin/derive", post(derive))
}

fn packs() -> Value {
    let rows: Vec<Value> = skin::names()
        .into_iter()
        .map(|(id, name)| json!({ "id": id, "name": name }))
        .collect();
    json!(rows)
}

async fn read(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    match st.store.read(current) {
        Ok((cur, rev)) => json(
            StatusCode::OK,
            json!({ "settings": cur, "packs": packs(), "rev": rev }),
        ),
        Err(e) => internal(e),
    }
}

/// Both modes solved at AA, or the 400 the panel shows.
fn solved(seeds: &[String]) -> std::result::Result<(Derived, Derived), Box<Response>> {
    css::derive_both(seeds).map_err(|e| {
        Box::new(json(
            StatusCode::BAD_REQUEST,
            json!({ "error": "bad_seeds", "detail": e.to_string() }),
        ))
    })
}

async fn save(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<SkinSettings>,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    match &b.default {
        Base::Pack(id) if !skin::known(id) => {
            return err(StatusCode::BAD_REQUEST, "unknown_skin");
        }
        Base::Seeds(seeds) => {
            if let Err(r) = solved(seeds) {
                return *r;
            }
        }
        Base::Pack(_) => {}
    }
    let text = json!(b).to_string();
    let by = s.user.to_string();
    match st.store.write(|c| super::db::insert(c, KEY, &text, &by)) {
        Ok(rev) => json(
            StatusCode::OK,
            json!({ "ok": true, "rev": rev, "settings": b }),
        ),
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
struct Seeds {
    seeds: Vec<String>,
}

fn out(d: &Derived) -> Value {
    let nudges: Vec<String> = d.nudges.iter().map(ToString::to_string).collect();
    json!({ "tokens": d.tokens, "nudges": nudges })
}

async fn derive(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<Seeds>,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    match solved(&b.seeds) {
        Ok((dark, light)) => json(
            StatusCode::OK,
            json!({ "dark": out(&dark), "light": out(&light) }),
        ),
        Err(r) => *r,
    }
}
