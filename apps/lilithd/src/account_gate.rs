//! W3-03: gates for the public add-a-passkey paths ([`crate::account_recovery`]): the
//! kernel limiter keyed on client IP AND the presented code, token or challenge, and CSRF
//! required only when a session cookie rides along.

use axum::body::{to_bytes, Body};
use axum::extract::{FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{header, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use lilith_auth::session::http::{CsrfGuard, Refusal};
use lilith_auth::session::Session;
use lilith_kernel::limits::{AccountId, Limit, RateLimit};

use crate::state::err;

/// Tries per client and per code: a burst of 5, then one a minute.
pub const LIMIT: Limit = Limit {
    burst: 5,
    per_sec: 1.0 / 60.0,
};

/// Buffer the small body; key the limiter on the code, token or challenge it names.
pub async fn limit(State(rl): State<RateLimit>, req: Request, next: Next) -> Response {
    let (mut parts, body) = req.into_parts();
    let Ok(bytes) = to_bytes(body, 64 * 1024).await else {
        return err(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    };
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let key = ["code", "token", "challenge"]
        .iter()
        .find_map(|k| v.get(k)?.as_str())
        .map(|s| s.chars().filter(char::is_ascii_alphanumeric).take(80))
        .map(|c| c.collect::<String>().to_ascii_lowercase());
    parts.extensions.insert(AccountId(key.unwrap_or_default()));
    let req = Request::from_parts(parts, Body::from(bytes));
    match rl.check(&req) {
        Ok(()) => next.run(req).await,
        Err(ms) => {
            let mut res = err(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
            if let Ok(v) = ms.div_ceil(1000).max(1).to_string().parse() {
                res.headers_mut().insert(header::RETRY_AFTER, v);
            }
            res
        }
    }
}

/// CSRF only when a session rides along (a signed-in tab must not be driven cross-site).
pub struct CsrfIfSession;

impl<S: Send + Sync> FromRequestParts<S> for CsrfIfSession {
    type Rejection = Refusal;
    async fn from_request_parts(parts: &mut Parts, s: &S) -> Result<Self, Refusal> {
        if parts.extensions.get::<Session>().is_some() {
            CsrfGuard::from_request_parts(parts, s).await?;
        }
        Ok(Self)
    }
}
