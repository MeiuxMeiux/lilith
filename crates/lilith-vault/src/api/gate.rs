//! Who may call the vault: a stepped-up human with the live RBAC permission.

use axum::extract::FromRequestParts;
use axum::http::{header, request::Parts, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_auth::rbac;
use lilith_auth::session::http::{RequireSession, RequireStepUp};
use lilith_auth::session::Session;
use lilith_store::Ulid;

use super::{VaultApi, PERM};
use crate::VaultError;

/// A JSON error body with a fixed code.
pub(crate) fn deny(code: StatusCode, error: &str) -> Response {
    let body = format!(r#"{{"error":"{error}"}}"#);
    (code, [(header::CONTENT_TYPE, "application/json")], body).into_response()
}

/// Agent tokens (A2-08) arrive as an `Authorization` credential: never a human.
fn agent(parts: &Parts) -> Option<Response> {
    parts
        .headers
        .contains_key(header::AUTHORIZATION)
        .then(|| deny(StatusCode::FORBIDDEN, "human_session_required"))
}

/// A human, stepped up within 5 minutes. Built only from an A2-04 cookie [`Session`]
/// (a type nothing outside lilith-auth can construct); a request carrying any
/// `Authorization` credential is refused 403 before the session is even looked at.
#[derive(Debug, Clone)]
pub struct Human(pub Session);

impl<S: Send + Sync> FromRequestParts<S> for Human {
    type Rejection = Response;
    async fn from_request_parts(parts: &mut Parts, st: &S) -> Result<Self, Response> {
        if let Some(r) = agent(parts) {
            return Err(r);
        }
        match RequireStepUp::from_request_parts(parts, st).await {
            Ok(RequireStepUp(s)) => Ok(Self(s)),
            Err(r) => Err(r.into_response()),
        }
    }
}

/// A human with a live session (no step-up): enough to read metadata.
#[derive(Debug, Clone)]
pub(super) struct Viewer(pub Session);

impl<S: Send + Sync> FromRequestParts<S> for Viewer {
    type Rejection = Response;
    async fn from_request_parts(parts: &mut Parts, st: &S) -> Result<Self, Response> {
        if let Some(r) = agent(parts) {
            return Err(r);
        }
        match RequireSession::from_request_parts(parts, st).await {
            Ok(RequireSession(s)) => Ok(Self(s)),
            Err(r) => Err(r.into_response()),
        }
    }
}

/// Live RBAC check, straight from the database on every request: the refusal, if any.
pub(super) fn refused(api: &VaultApi, user: Ulid) -> Option<Response> {
    let can = api.vault.store.read(|c| {
        rbac::can(c, user, PERM).map_err(|e| match e {
            rbac::Error::Store(e) => e,
            _ => lilith_store::Error::Refused("rbac".into()),
        })
    });
    match can {
        Ok(true) => None,
        Ok(false) => Some(deny(StatusCode::FORBIDDEN, "forbidden")),
        Err(_) => Some(deny(StatusCode::INTERNAL_SERVER_ERROR, "rbac")),
    }
}

/// Map a vault error to a response that names no value and no path.
pub(super) fn vault_err(e: &VaultError) -> Response {
    match e {
        VaultError::NotFound => deny(StatusCode::NOT_FOUND, "not_found"),
        VaultError::Invalid(_) => deny(StatusCode::BAD_REQUEST, "invalid"),
        VaultError::SentToClient => deny(StatusCode::CONFLICT, "sent_to_client"),
        _ => deny(StatusCode::INTERNAL_SERVER_ERROR, "vault"),
    }
}
