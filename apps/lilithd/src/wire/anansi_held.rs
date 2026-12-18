//! W3-06b held inbox admin API (the panel is a later card). Signed in, `anansi.moderate`
//! checked live (core perm, registered in rbac v4; admin + moderator), CSRF on POST:
//! - GET  /admin/api/held: open rows, oldest first (form fields minus Anansi's own).
//! - POST /admin/api/held/{id}/release: mark `released`, then replay the body into its
//!   handler once (the subscribe runner; no bot checks, a person has looked).
//! - POST /admin/api/held/{id}/discard-mark: mark `discarded`. Never DELETE: rows stay.
//!
//! The mark is the claim (one UPDATE on an open row), so a double release runs once.
//! Every decision is an audit row. Tickets reports replay via `tickets_held` (T4b).

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use lilith_anansi::{Held, HeldRow};
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use serde_json::json;

use crate::audit::append_on;
use crate::perms::role_with;
use crate::state::{err, internal, json, AppState};

/// Permission for the held inbox.
pub const PERM: &str = "anansi.moderate";
const OWN: [&str; 5] = ["_t", "_n", "_pc", "_ps", "website"];

/// Replays a released body into the handler for `route` (args: route, body, origin).
pub type Release = Arc<dyn Fn(&str, &[u8], &str) -> Result<(), String> + Send + Sync>;

#[derive(Clone)]
struct St {
    app: AppState,
    held: Held,
    release: Release,
}

/// The routes (merged under the session layer).
pub fn routes(app: AppState, held: Held, release: Release) -> Router {
    let st = St { app, held, release };
    Router::new()
        .route("/admin/api/held", get(list))
        .route("/admin/api/held/{id}/release", post(release_one))
        .route("/admin/api/held/{id}/discard-mark", post(discard))
        .with_state(st)
}

fn row(r: &HeldRow) -> serde_json::Value {
    let fields: serde_json::Map<String, serde_json::Value> = form_urlencoded::parse(&r.body)
        .filter(|(k, _)| !OWN.contains(&k.as_ref()))
        .map(|(k, v)| (k.into_owned(), v.into_owned().into()))
        .collect();
    json!({
        "id": r.id, "route": r.route, "verdict": r.verdict, "score": r.score,
        "reason": r.reason, "held_ms": r.held_ms, "fields": fields,
    })
}

async fn list(State(st): State<St>, RequireSession(s): RequireSession) -> Response {
    if let Err(r) = role_with(&st.app, s.user, PERM) {
        return *r;
    }
    match st.held.open(200) {
        Ok(rows) => json(
            StatusCode::OK,
            json!({ "held": rows.iter().map(row).collect::<Vec<_>>() }),
        ),
        Err(e) => internal(e),
    }
}

async fn release_one(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    decide(&st, s.user, &id, "released").await
}

async fn discard(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    decide(&st, s.user, &id, "discarded").await
}

async fn decide(st: &St, user: lilith_store::Ulid, id: &str, decision: &'static str) -> Response {
    if let Err(r) = role_with(&st.app, user, PERM) {
        return *r;
    }
    let found = match st.held.get(id) {
        Ok(Some(r)) => r,
        Ok(None) => return err(StatusCode::NOT_FOUND, "unknown_held"),
        Err(e) => return internal(e),
    };
    let now = u64::try_from(super::now_ms()).unwrap_or(0);
    match st.held.mark(id, decision, now) {
        Ok(true) => {}
        Ok(false) => return err(StatusCode::CONFLICT, "already_reviewed"),
        Err(e) => return internal(e),
    }
    let mut outcome = "ok";
    if decision == "released" {
        let (run, body, route) = (st.release.clone(), found.body.clone(), found.route.clone());
        #[cfg(feature = "tickets")]
        let run = super::tickets_gate::tickets::bot::held::wrap(run, &st.app.store);
        let origin = st.app.origin.clone();
        let r = tokio::task::spawn_blocking(move || run(&route, &body, &origin)).await;
        if !matches!(r, Ok(Ok(()))) {
            outcome = "replay_failed";
        }
    }
    let (u, action) = (user.to_string(), format!("anansi.held_{decision}"));
    let data = json!({ "route": found.route, "outcome": outcome }).to_string();
    if let Err(e) = st.app.store.write(|c| append_on(c, &u, &action, id, &data)) {
        return internal(e);
    }
    if outcome != "ok" {
        return err(StatusCode::BAD_GATEWAY, "replay_failed");
    }
    json(StatusCode::OK, json!({ "ok": true, "decision": decision }))
}

/// The held-inbox replay: a released subscribe runs the mail list runner once (links: origin).
#[allow(unused_variables)]
pub fn release(w: &super::Wiring) -> Release {
    let w = w.clone();
    Arc::new(move |route, body, origin| {
        #[cfg(feature = "mail")]
        if route == super::anansi::SUBSCRIBE {
            use lilith_plugin_mail::lists::{Action, Call, Reply};
            let host = url::Url::parse(origin).map_err(|e| e.to_string())?;
            let from = format!("no-reply@{}", host.host_str().unwrap_or("localhost"));
            let base = format!("{origin}/p/mail");
            let token = String::from_utf8_lossy(body).into_owned();
            let (action, ip) = (Action::Subscribe, None);
            let call = Call { action, token, ip };
            return match super::mail::list_from(&w, call, (&from, &base), super::now_ms()) {
                Reply::Failed => Err("mail list runner failed".into()),
                _ => Ok(()),
            };
        }
        Err(format!("no replay for {route}"))
    })
}
