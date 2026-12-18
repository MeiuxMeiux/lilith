//! GET /admin/api/status (W6-03b): what the admin banner reads. Session + live RBAC
//! (settings.edit, owner/admin); the public `/health` stays a bare `ok`.

use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::get;
use axum::Router;
use lilith_auth::session::http::RequireSession;
use serde_json::json;

use crate::budgets::PERM;
use crate::crashguard::Guard;
use crate::perms::role_with;
use crate::state::{json, AppState};

const CLEAR: &str = "fix the failing plugin, restart once with --no-safe-mode, then stop \
    the server cleanly; the clean stop ends the streak";

pub fn routes(guard: Guard) -> Router<AppState> {
    let status = move |State(st): State<AppState>, RequireSession(s): RequireSession| {
        let safe = guard.safe.clone();
        async move {
            if let Err(r) = role_with(&st, s.user, PERM) {
                return *r;
            }
            let body = match safe {
                Some(s) => json!({ "safe_mode": true, "since_ms": s.since_ms,
                    "streak": s.streak, "clear": CLEAR }),
                None => json!({ "safe_mode": false }),
            };
            json(StatusCode::OK, body)
        }
    };
    Router::new().route("/admin/api/status", get(status))
}
