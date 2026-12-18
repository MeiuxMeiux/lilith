//! DD-14 readiness routes over `src/readiness/` (the registry, product rows and switch state).
//! - GET /admin/api/readiness -> {checks: [{id, label, ok, reason, fix}],
//!   switches: [{key, label, on, needs, red, override}]} (perm settings.edit)
//! - PUT /admin/api/switches/{key} {on, override?, reason?} -> {key, on, override}
//!   409 {error: not_ready, red: [id]} while a needed check is red and no override;
//!   an override is owner-only (403), needs step-up (401 step_up_required) and a reason of
//!   10+ chars (400 reason); it is audited and the switch stays listed with its red checks.
//!   Turning off always works and clears the override. "Take bookings" also sets runs.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, put};
use axum::{Json, Router};
use lilith_auth::session::http::{CsrfGuard, Refusal, RequireSession};
use serde::Deserialize;
use serde_json::json;

#[path = "../readiness/mod.rs"]
pub mod core;
pub use core::store::{is_on, Override, State as SwitchState};
pub use core::{Readiness, Verdict};

use crate::perms::role_with;
use crate::state::{err, internal, json as reply, AppState};

/// Rows for `perms::table()` (to chain where the routes are mounted).
pub const ROUTES: &str = "\
GET /admin/api/readiness session:live perm settings.edit
PUT /admin/api/switches/{key} session:live perm settings.edit, CSRF; override: live owner + step-up";

const PERM: &str = "settings.edit";
pub const REASON_MIN: usize = 10;

pub fn routes(app: AppState) -> Router {
    Router::new()
        .route("/admin/api/readiness", get(state))
        .route("/admin/api/switches/{key}", put(set))
        .with_state(app)
}

async fn state(State(st): State<AppState>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st, s.user, PERM) {
        return *r;
    }
    let now = core::checks(&st);
    let mut rows = Vec::new();
    for sw in core::switches(&st) {
        let cur = match core::store::get(&st, &sw.key) {
            Ok(v) => v,
            Err(e) => return internal(e),
        };
        let red: Vec<String> = core::red(&sw, &now).into_iter().map(|c| c.id).collect();
        let o = cur.r#override.filter(|_| cur.on);
        rows.push(
            json!({ "key": sw.key, "label": sw.label, "on": cur.on, "needs": sw.needs,
                          "red": red, "override": o }),
        );
    }
    let checks: Vec<_> = now
        .into_iter()
        .map(|c| {
            json!({ "id": c.id, "label": c.label,
        "ok": c.ok, "reason": c.reason, "fix": c.fix })
        })
        .collect();
    reply(
        StatusCode::OK,
        json!({ "checks": checks, "switches": rows }),
    )
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Body {
    on: bool,
    #[serde(default)]
    r#override: bool,
    #[serde(default)]
    reason: String,
}

async fn set(
    State(st): State<AppState>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(key): Path<String>,
    Json(b): Json<Body>,
) -> Response {
    let role = match role_with(&st, s.user, PERM) {
        Ok(r) => r,
        Err(r) => return *r,
    };
    let Some(sw) = core::switches(&st).into_iter().find(|w| w.key == key) else {
        return err(StatusCode::NOT_FOUND, "unknown_switch");
    };
    let red: Vec<String> = match b.on {
        true => core::red(&sw, &core::checks(&st))
            .into_iter()
            .map(|c| c.id)
            .collect(),
        false => Vec::new(),
    };
    let by = s.user.to_string();
    let mut next = SwitchState {
        on: b.on,
        r#override: None,
    };
    if !red.is_empty() {
        if !b.r#override {
            return reply(
                StatusCode::CONFLICT,
                json!({ "error": "not_ready", "red": red }),
            );
        }
        if role != "owner" {
            return err(StatusCode::FORBIDDEN, "forbidden");
        }
        if !s.stepped_up() {
            return Refusal::StepUp.into_response();
        }
        let reason = b.reason.trim();
        if reason.chars().count() < REASON_MIN {
            return err(StatusCode::BAD_REQUEST, "reason");
        }
        let at = core::store::stamp();
        next.r#override = Some(Override {
            by: by.clone(),
            at,
            reason: reason.into(),
            red,
        });
    }
    match core::store::set(&st, &key, &next, &by).and_then(|()| follow(&st, &key, next.on)) {
        Ok(()) => reply(
            StatusCode::OK,
            json!({ "key": key, "on": next.on, "override": next.r#override }),
        ),
        Err(e) => internal(e),
    }
}

fn follow(st: &AppState, key: &str, on: bool) -> lilith_store::Result<()> {
    #[cfg(feature = "runs")]
    if key == super::runs::SWITCH {
        return super::runs::follow(&st.store, on).map_err(lilith_store::Error::Refused);
    }
    let _ = (st, key, on);
    Ok(())
}
