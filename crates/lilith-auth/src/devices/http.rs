//! HTTP mapping for device refusals. Missing step-up is the session layer's 401 with
//! the `WWW-Authenticate: StepUp` hint; everything else is a small JSON error.

use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

use super::Error;
use crate::rbac;
use crate::session::http::Refusal;

impl Error {
    /// Status and stable error code for this refusal (500 for internal failures).
    pub fn status(&self) -> (StatusCode, &'static str) {
        match self {
            Error::StepUp => (StatusCode::UNAUTHORIZED, "step_up_required"),
            Error::LastPasskey => (StatusCode::CONFLICT, "last_passkey"),
            Error::UnknownDevice(_) => (StatusCode::NOT_FOUND, "unknown_device"),
            Error::BadLabel => (StatusCode::BAD_REQUEST, "bad_label"),
            Error::LinkUnknown => (StatusCode::NOT_FOUND, "link_unknown"),
            Error::LinkUsed => (StatusCode::GONE, "link_used"),
            Error::LinkExpired => (StatusCode::GONE, "link_expired"),
            Error::LinkRevoked => (StatusCode::FORBIDDEN, "link_revoked"),
            Error::LinkBusy => (StatusCode::CONFLICT, "link_busy"),
            Error::NotYourCeremony => (StatusCode::FORBIDDEN, "not_your_ceremony"),
            Error::Forbidden(_)
            | Error::Rbac(rbac::Error::Forbidden(_) | rbac::Error::UnknownUser(_)) => {
                (StatusCode::FORBIDDEN, "forbidden")
            }
            Error::Passkey(_) => (StatusCode::BAD_REQUEST, "passkey_rejected"),
            _ => (StatusCode::INTERNAL_SERVER_ERROR, "internal"),
        }
    }
}

impl IntoResponse for Error {
    fn into_response(self) -> Response {
        if matches!(self, Error::StepUp) {
            return Refusal::StepUp.into_response();
        }
        let (code, err) = self.status();
        let body = format!(r#"{{"error":"{err}"}}"#);
        (code, [(header::CONTENT_TYPE, "application/json")], body).into_response()
    }
}
