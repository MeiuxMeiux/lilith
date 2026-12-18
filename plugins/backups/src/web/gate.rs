//! Owner gate: the session's role is read live on every request (never from a token);
//! writes also need a step-up in the last 5 minutes. Refusals are small JSON bodies.

use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_auth::rbac;
use lilith_store::Ulid;

use super::BackupsWeb;

/// A JSON answer with `no-store` (every backups answer is owner-private).
pub(crate) fn json(status: StatusCode, v: &serde_json::Value) -> Response {
    let headers = [
        (axum::http::header::CONTENT_TYPE, "application/json"),
        (axum::http::header::CACHE_CONTROL, "no-store"),
    ];
    (status, headers, v.to_string()).into_response()
}

pub(crate) fn refuse(status: StatusCode, error: &str) -> Response {
    json(status, &serde_json::json!({ "error": error }))
}

impl BackupsWeb {
    /// The owner behind `head`, else the refusal to send: 401 `sign_in`, 403
    /// `owner_only`, or (when `step` is set and the step-up is stale) 403 `step_up`.
    /// The refusal is boxed so `Result` stays small (clippy `result_large_err`).
    pub(crate) fn owner(&self, head: &HeaderMap, step: bool) -> Result<Ulid, Box<Response>> {
        let s = self
            .host
            .session(head)
            .ok_or_else(|| Box::new(refuse(StatusCode::UNAUTHORIZED, "sign_in")))?;
        let role = self
            .store
            .read(|c| Ok(rbac::role_of(c, s.user).ok()))
            .map_err(|_| Box::new(refuse(StatusCode::INTERNAL_SERVER_ERROR, "store")))?;
        if role.as_deref() != Some(rbac::OWNER) {
            return Err(Box::new(refuse(StatusCode::FORBIDDEN, "owner_only")));
        }
        if step && !s.stepped_up() {
            return Err(Box::new(refuse(StatusCode::FORBIDDEN, "step_up")));
        }
        Ok(s.user)
    }
}
