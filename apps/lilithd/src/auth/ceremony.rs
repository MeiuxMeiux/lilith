//! The passkey assertion shared by sign-in and step-up, on the relying party that matches
//! the request's `Origin` (HEARTH-01: the primary, or an address the owner added).

use axum::http::{header, HeaderMap, StatusCode};
use axum::response::Response;
use lilith_auth::devices::Devices;
use lilith_auth::webauthn::{Error as WaError, Passkeys, SignIn};
use lilith_store::Ulid;
use serde_json::json;

use super::gate::too_many;
use super::Finish;
use crate::state::{err, internal, AppState};

/// The browser's `Origin` header, if it sent one.
pub fn origin(h: &HeaderMap) -> Option<&str> {
    h.get(header::ORIGIN).and_then(|v| v.to_str().ok())
}

/// The passkey service for this request's origin (unknown or none = the primary).
pub fn passkeys(st: &AppState, h: &HeaderMap) -> Result<Passkeys, Box<Response>> {
    st.passkeys
        .at(&st.store, origin(h))
        .map_err(|e| Box::new(internal(e)))
}

/// The device service on this request's relying party.
pub fn devices(st: &AppState, h: &HeaderMap) -> Result<Devices, Box<Response>> {
    Ok(st.devices.on(passkeys(st, h)?))
}

/// Start a passkey assertion for `issuer` (sign-in and step-up share the ceremony);
/// an issuer holding too many live challenges gets 429 `too_many_challenges`.
pub fn start(st: &AppState, h: &HeaderMap, issuer: &str) -> Response {
    let pk = match passkeys(st, h) {
        Ok(p) => p,
        Err(r) => return *r,
    };
    match pk.start_sign_in_for(&st.store, issuer) {
        Ok((id, rcr)) => crate::state::json(
            StatusCode::OK,
            json!({ "challenge": id.to_string(), "options": rcr }),
        ),
        Err(WaError::TooManyChallenges) => too_many("too_many_challenges", 60),
        Err(e) => internal(e),
    }
}

/// Finish an assertion; any refusal is 401 `passkey_refused`.
pub fn assertion(st: &AppState, h: &HeaderMap, f: &Finish) -> Result<SignIn, Box<Response>> {
    let id: Ulid = f
        .challenge
        .parse()
        .map_err(|_| Box::new(err(StatusCode::BAD_REQUEST, "bad_challenge")))?;
    passkeys(st, h)?
        .finish_sign_in(&st.store, id, &f.credential)
        .map_err(|_| Box::new(err(StatusCode::UNAUTHORIZED, "passkey_refused")))
}
