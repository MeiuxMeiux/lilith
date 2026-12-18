//! `POST /admin/feed-token` (under `/p/calendar`): mint the private ICS feed URL.
//! The host's plugin gate already asked for a session (401) and CSRF (403); the
//! [`FeedGate`] the host supplies answers who is calling, whether they hold
//! [`MANAGE_PERM`] (403) and a fresh step-up (401 `step_up_required`), and writes the
//! audit row. Every mint revokes the live token ([`Calendar::rotate_token`]), so the
//! answer `{path, url}` is the only copy (no-store). The audit row never carries it.

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;
use serde_json::json;

use crate::store::Calendar;

/// The manifest permission behind the feed and import settings.
pub const MANAGE_PERM: &str = "calendar.manage";
/// The audit action of each mint.
pub const ROTATE_ACTION: &str = "calendar.feed.rotate";

/// Why the host refused the caller.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// No live session.
    SignIn,
    /// Signed in, but the step-up is missing or stale.
    StepUp,
    /// Lacks [`MANAGE_PERM`].
    Forbidden,
    /// The host could not answer.
    Broken,
}

/// The host's half: identity, permission and audit.
pub trait FeedGate: Send + Sync {
    /// The caller's user id when they may manage the feed now.
    fn manager(&self, req: &Request) -> Result<String, Refused>;
    /// The caller's user id when they hold [`MANAGE_PERM`] (reads need no step-up).
    fn viewer(&self, req: &Request) -> Result<String, Refused>;
    /// Append `action` by `actor` to the host's audit log.
    fn audit(&self, actor: &str, action: &str) -> Result<(), String>;
}

#[derive(Clone)]
struct St {
    cal: Calendar,
    gate: Arc<dyn FeedGate>,
    base: String,
}

/// The mint route; `base` is the site origin for the absolute URL (`https://<domain>`).
pub fn admin(cal: Calendar, gate: Arc<dyn FeedGate>, base: &str) -> Router {
    let base = base.trim_end_matches('/').to_string();
    Router::new()
        .route("/admin/feed-token", post(mint))
        .with_state(St { cal, gate, base })
}

fn js(code: StatusCode, v: serde_json::Value) -> Response {
    let ct = (header::CONTENT_TYPE, "application/json");
    (
        code,
        [ct, (header::CACHE_CONTROL, "no-store")],
        v.to_string(),
    )
        .into_response()
}

fn refuse(code: StatusCode, msg: &str) -> Response {
    js(code, json!({ "error": msg }))
}

async fn mint(State(st): State<St>, req: Request) -> Response {
    let actor = match st.gate.manager(&req) {
        Ok(a) => a,
        Err(Refused::SignIn) => return refuse(StatusCode::UNAUTHORIZED, "sign_in_required"),
        Err(Refused::StepUp) => {
            // Same hint as lilith-auth: the admin shell prompts for step-up, then retries.
            let mut r = refuse(StatusCode::UNAUTHORIZED, "step_up_required");
            let hint = HeaderValue::from_static("StepUp max_age=300");
            r.headers_mut().insert(header::WWW_AUTHENTICATE, hint);
            return r;
        }
        Err(Refused::Forbidden) => return refuse(StatusCode::FORBIDDEN, "forbidden"),
        Err(Refused::Broken) => return refuse(StatusCode::INTERNAL_SERVER_ERROR, "internal"),
    };
    // One short write each (the feed route reads the store inline the same way).
    let minted = st.cal.rotate_token().map_err(|e| e.to_string());
    let Ok(token) = minted.and_then(|t| st.gate.audit(&actor, ROTATE_ACTION).map(|()| t)) else {
        return refuse(StatusCode::INTERNAL_SERVER_ERROR, "internal");
    };
    let path = format!("/p/calendar/feed/{token}.ics");
    let url = format!("{}{path}", st.base);
    let mut r = js(StatusCode::OK, json!({ "path": path, "url": url }));
    let h = r.headers_mut();
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    r
}
