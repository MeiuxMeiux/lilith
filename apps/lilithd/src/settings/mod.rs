//! W1-33: plugin settings for the plugin-settings panel (plugins.manage, checked live).
//! - GET /admin/api/plugins/settings      -> `[{id, label}]`, plugins with a schema
//! - GET /admin/api/plugins/{id}/settings -> `{schema, values}` (latest saved, else {})
//! - PUT /admin/api/plugins/{id}/settings `{settings}` (CSRF) -> checked against the
//!   schema ([`check`]); saved as a NEW revision row, never overwritten or deleted, with
//!   a `plugin.settings` audit row (changed keys, never values) in the same tx ([`audit`]).
//!
//! Schemas come from `Plugin::settings_schema` (embedded by the plugin crate).
//! W3-07b skin settings live in [`skin`]; the visitor choice route in `crate::skin::route`.

mod audit;
mod check;
pub(crate) mod db;
#[cfg(feature = "passphrase")]
pub mod passphrase;
pub mod seed;
pub mod skin;

pub use db::migration;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::perms::role_with;
use crate::plugins::PERM;
use crate::state::{err, internal, json, AppState};

pub fn routes() -> Router<AppState> {
    let r = Router::new()
        .route("/admin/api/plugins/settings", get(list))
        .route("/admin/api/plugins/{id}/settings", get(one).put(save))
        .merge(skin::routes())
        .merge(crate::skin::route::routes())
        .merge(crate::skin::votes_route::routes());
    #[cfg(feature = "passphrase")]
    let r = r.merge(passphrase::routes());
    r
}

/// (id, name, schema) of every compiled plugin whose embedded schema parses.
fn schemas(st: &AppState) -> Vec<(String, String, Value)> {
    st.compiled
        .iter()
        .filter_map(|p| {
            let (m, _) = lilith_sdk::Manifest::parse(p.manifest()).ok()?;
            let s: Value = serde_json::from_str(p.settings_schema()?).ok()?;
            (s.get("type") == Some(&json!("object"))).then_some((m.id, m.name, s))
        })
        .collect()
}

fn schema_of(st: &AppState, id: &str) -> Option<Value> {
    schemas(st).into_iter().find(|s| s.0 == id).map(|s| s.2)
}

async fn list(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let rows: Vec<_> = schemas(&st)
        .into_iter()
        .map(|(id, label, _)| json!({ "id": id, "label": label }))
        .collect();
    json(StatusCode::OK, json!(rows))
}

async fn one(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let Some(schema) = schema_of(&st, &id) else {
        return err(StatusCode::NOT_FOUND, "no_settings");
    };
    let latest = st.store.read(|c| db::latest(c, &id));
    match latest {
        Ok(row) => {
            let values = row
                .and_then(|r| serde_json::from_str::<Value>(&r.0).ok())
                .unwrap_or_else(|| json!({}));
            json(
                StatusCode::OK,
                json!({ "schema": schema, "values": values }),
            )
        }
        Err(e) => internal(e),
    }
}

#[derive(Deserialize)]
struct Save {
    settings: Value,
}

async fn save(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<Save>,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let Some(schema) = schema_of(&st, &id) else {
        return err(StatusCode::NOT_FOUND, "no_settings");
    };
    let clean = match check::check(&schema, &b.settings, 0, "") {
        Ok(v) => v,
        Err((code, key)) => {
            return json(
                StatusCode::BAD_REQUEST,
                json!({ "error": code, "key": key }),
            );
        }
    };
    let saved = st
        .store
        .write(|c| audit::save(c, &id, &clean, &s.user.to_string()));
    match saved {
        Ok(rev) => json(
            StatusCode::OK,
            json!({ "ok": true, "rev": rev, "values": clean }),
        ),
        Err(e) => internal(e),
    }
}
