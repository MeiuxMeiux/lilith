//! Response helpers for the routes: JSON and typed bodies (never cached, nosniff),
//! error bodies, and the browser-navigation test.

use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};

/// A JSON response that is never cached.
pub fn js(code: StatusCode, v: &Value) -> Response {
    typed(code, v.to_string(), "application/json")
}

/// A body with a content type, `no-store`.
pub fn typed(code: StatusCode, body: String, ct: &'static str) -> Response {
    let mut r = (code, body).into_response();
    let h = r.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(ct));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    r
}

/// `{"error": code}`.
pub fn error(code: StatusCode, err: &str) -> Response {
    js(code, &json!({ "error": err }))
}

/// A library error: `Invalid` = 422 with its text, `Busy` = 429, anything else 500.
pub fn failed(e: &crate::Error) -> Response {
    match e {
        crate::Error::Invalid(m) => js(
            StatusCode::UNPROCESSABLE_ENTITY,
            &json!({"error": "dantalion.invalid", "why": m}),
        ),
        crate::Error::Busy(m) => js(
            StatusCode::TOO_MANY_REQUESTS,
            &json!({"error": "dantalion.busy", "why": m}),
        ),
        _ => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// A browser navigation.
pub fn wants_html(h: &HeaderMap) -> bool {
    let a = h.get(header::ACCEPT).and_then(|v| v.to_str().ok());
    a.is_some_and(|a| a.contains("text/html"))
}
