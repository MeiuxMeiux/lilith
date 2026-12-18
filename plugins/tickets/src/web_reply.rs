//! JSON answers for the tickets routes (also used by lilithd's staff API).

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

use crate::Error;

/// A JSON response (never cached).
pub fn json(code: StatusCode, body: Value) -> Response {
    let mut res = (code, body.to_string()).into_response();
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json"),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    res
}

/// `{error: code}` (plus `field` when given) with a status.
pub fn fail(code: StatusCode, what: &str, field: Option<&str>) -> Response {
    let mut b = json!({ "error": what });
    if let Some(f) = field {
        b["field"] = json!(f);
    }
    json(code, b)
}

/// A typed book refusal as its HTTP answer (`{error, field?}`; transitions add from/to).
pub fn refuse(e: &Error) -> Response {
    let code = match e.code() {
        "too_large" => StatusCode::PAYLOAD_TOO_LARGE,
        "not_found" => StatusCode::NOT_FOUND,
        "bad_transition" => StatusCode::CONFLICT,
        "over_quota" => StatusCode::INSUFFICIENT_STORAGE,
        "store" | "bad_origin" => StatusCode::INTERNAL_SERVER_ERROR,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    if let Error::BadTransition { from, to } = e {
        let b = json!({ "error": e.code(), "from": from.as_str(), "to": to.as_str() });
        return json(code, b);
    }
    fail(code, e.code(), e.field())
}

/// What the host did with an anonymous post that failed the bot check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// Kept in the host's held inbox for a person to release: 200 `{held: true}`.
    Kept,
    /// Over a rate cap: 429 `slow_down`, retry after this many seconds.
    Limited(u64),
    /// Refused: 403 `bot`.
    Refused,
}

impl Hold {
    /// The JSON answer (a no-JS post turns 200 `{held}` into the "awaiting review" page).
    pub fn answer(self) -> Response {
        let secs = match self {
            Self::Kept => return json(StatusCode::OK, json!({ "held": true })),
            Self::Refused => return fail(StatusCode::FORBIDDEN, "bot", None),
            Self::Limited(s) => s.max(1),
        };
        let mut r = fail(StatusCode::TOO_MANY_REQUESTS, "slow_down", None);
        if let Ok(v) = HeaderValue::from_str(&secs.to_string()) {
            r.headers_mut().insert(header::RETRY_AFTER, v);
        }
        r
    }
}
