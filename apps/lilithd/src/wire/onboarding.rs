//! DS-64 first-run checklist (product-neutral). The steps are product data in
//! `<product>/site/settings/onboarding/steps.toml` (`[[steps]] id, label, hint, panel`), found
//! beside the data dir like the product's skins and brand. Each `id` names a check in
//! `onboarding_checks.rs`; an unknown id, or one whose plugin is off or not built, is skipped.
//! No file = no steps. Only holders of `settings.edit` see steps (others get none, hidden).
//! - GET  /admin/api/onboarding -> {dismissed, steps: [{id, label, hint, panel, done}]}
//! - POST /admin/api/onboarding/dismiss -> {dismissed: true} (CSRF; per account, append-only)

use std::path::{Path, PathBuf};

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_store::Ulid;
use serde::Deserialize;
use serde_json::json;

use crate::perms::role_with;
use crate::state::{internal, json as reply, AppState};

#[path = "onboarding_checks.rs"]
mod checks;

const BASE: &str = "/admin/api/onboarding";
/// The perm that makes someone the site's runner (owner and admins by default).
const PERM: &str = "settings.edit";

#[derive(Debug, Deserialize)]
struct File {
    #[serde(default)]
    steps: Vec<Step>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub hint: String,
    #[serde(default)]
    pub panel: String,
}

/// GET state + POST dismiss (merged under the session layer).
pub fn routes(app: AppState) -> Router {
    Router::new()
        .route(BASE, get(state))
        .route(&format!("{BASE}/dismiss"), post(dismiss))
        .with_state(app)
}

/// Where a product keeps its steps: `<data dir>/../site/settings/onboarding/steps.toml`.
pub fn steps_file(data: &Path) -> Option<PathBuf> {
    Some(data.parent()?.join("site/settings/onboarding/steps.toml"))
}

/// The product's steps in file order; a missing file is no steps, a bad one an error.
pub fn load(data: &Path) -> Result<Vec<Step>, String> {
    let Some(p) = steps_file(data) else {
        return Ok(Vec::new());
    };
    match std::fs::read_to_string(&p) {
        Ok(t) => toml::from_str::<File>(&t)
            .map(|f| f.steps)
            .map_err(|e| format!("{}: {e}", p.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", p.display())),
    }
}

fn key(user: Ulid) -> String {
    format!("lilith.onboarding.{user}")
}

fn dismissed(st: &AppState, user: Ulid) -> lilith_store::Result<bool> {
    let sql = "SELECT count(*) FROM plugin_settings_revs WHERE plugin = ?1";
    st.store
        .read(|c| c.one::<(i64,)>(sql, [key(user)]))
        .map(|(n,)| n > 0)
}

async fn state(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if role_with(&st, s.user, PERM).is_err() {
        return reply(StatusCode::OK, json!({ "dismissed": true, "steps": [] }));
    }
    let gone = match dismissed(&st, s.user) {
        Ok(v) => v,
        Err(e) => return internal(e),
    };
    let steps = match load(&st.data) {
        Ok(v) => v,
        Err(e) => return internal(e),
    };
    let mut rows = Vec::new();
    for step in steps {
        let done = match checks::done(&st, s.user, &step.id) {
            None => continue,
            Some(Ok(v)) => v,
            Some(Err(e)) => return internal(e),
        };
        let Step {
            id,
            label,
            hint,
            panel,
        } = step;
        let hint = checks::hint(&st, &id, hint);
        rows.push(json!({ "id": id, "label": label, "hint": hint, "panel": panel, "done": done }));
    }
    reply(StatusCode::OK, json!({ "dismissed": gone, "steps": rows }))
}

async fn dismiss(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let (k, by) = (key(s.user), s.user.to_string());
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX));
    let sql = "INSERT INTO plugin_settings_revs (plugin, rev, json, saved_ms, saved_by)
               SELECT ?1, COALESCE(MAX(rev), 0) + 1, '{\"dismissed\":true}', ?2, ?3
               FROM plugin_settings_revs WHERE plugin = ?1";
    match st.store.write(|c| c.execute(sql, (&k, now, &by))) {
        Ok(_) => reply(StatusCode::OK, json!({ "dismissed": true })),
        Err(e) => internal(e),
    }
}
