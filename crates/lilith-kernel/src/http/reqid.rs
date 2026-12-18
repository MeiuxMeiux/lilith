//! Request ids: a fresh v4 UUID per request, set on the request (for handlers), on the
//! response, and on a tracing span around the handler. A client-sent id is replaced,
//! never trusted, so logs cannot be forged or correlated across users by the client.

use axum::{
    extract::Request,
    http::{HeaderName, HeaderValue},
    middleware::Next,
    response::Response,
};
use tracing::Instrument;

/// The request id header name.
pub const REQUEST_ID: HeaderName = HeaderName::from_static("x-request-id");

/// Middleware: assign the id, run the handler inside a span carrying it.
pub async fn layer(mut req: Request, next: Next) -> Response {
    let id = uuid::Uuid::new_v4().to_string();
    let value = HeaderValue::from_str(&id).unwrap_or_else(|_| HeaderValue::from_static("-"));
    req.headers_mut().insert(REQUEST_ID, value.clone());
    // Path only: query strings can carry tokens and must never reach the logs.
    let span = tracing::info_span!(
        "request",
        id = %id,
        method = %req.method(),
        path = %req.uri().path(),
    );
    let mut res = next.run(req).instrument(span).await;
    res.headers_mut().insert(REQUEST_ID, value);
    res
}
