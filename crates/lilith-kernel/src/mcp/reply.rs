//! `POST /mcp` reply helpers: request id, 401, 429 and the generic 500 (SEC-ML M9).

use axum::{
    http::{header, HeaderValue, StatusCode},
    response::{IntoResponse, Response},
};

/// The shell's request id, cut to UUID characters (36 at most).
pub(super) fn request_id(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_hexdigit() || *c == '-')
        .take(36)
        .collect()
}

pub(super) fn too_many(ms: u64) -> Response {
    let mut res = StatusCode::TOO_MANY_REQUESTS.into_response();
    if let Ok(v) = HeaderValue::from_str(&ms.div_ceil(1000).max(1).to_string()) {
        res.headers_mut().insert(header::RETRY_AFTER, v);
    }
    res
}

pub(super) fn unauthorized() -> Response {
    let mut res = StatusCode::UNAUTHORIZED.into_response();
    res.headers_mut()
        .insert(header::WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    res
}

/// SEC-ML M9: a 500 carries `{"error":"internal","request":..}` and nothing else.
pub(super) fn internal(request: &str) -> Response {
    // Request ids are hex/dash (shell) or a ULID: nothing to escape.
    let body = format!("{{\"error\":\"internal\",\"request\":\"{request}\"}}");
    let ct = [(header::CONTENT_TYPE, "application/json")];
    (StatusCode::INTERNAL_SERVER_ERROR, ct, body).into_response()
}
