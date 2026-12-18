//! Public routes under `/p/pricing`:
//! - `GET /book`: the live book's published fields (items, knobs, combos; never the
//!   policy or coupon codes), `ETag` = the revision, `If-None-Match` answers 304.
//! - `POST /quote` `{"lines":[..],"coupons":[..]}`: rate limited by the host (429 +
//!   `Retry-After`), body capped, at most `MAX_LINES` lines, then the quote JSON. Any
//!   unusable coupon is the one neutral `coupon.invalid` (422).

use std::sync::Arc;

use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde_json::json;

use crate::books::Books;
use crate::host::Host;

/// Largest quote body accepted.
pub const MAX_BODY: usize = 16 * 1024;

#[derive(Clone)]
pub(crate) struct St {
    pub books: Books,
    pub host: Arc<dyn Host>,
}

pub(crate) fn js(code: StatusCode, v: &serde_json::Value) -> Response {
    let h = [
        (header::CONTENT_TYPE, "application/json"),
        (header::CACHE_CONTROL, "no-store"),
    ];
    (code, h, v.to_string()).into_response()
}

pub(crate) fn error(code: StatusCode, err: &str) -> Response {
    js(code, &json!({ "error": err }))
}

async fn book(State(s): State<St>, req: Request) -> Response {
    let live = match s.books.live() {
        Ok(Some(l)) => l,
        Ok(None) => return error(StatusCode::NOT_FOUND, "pricing.no_book"),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    let tag = format!("\"pricing-{}\"", live.version);
    let seen = req.headers().get(header::IF_NONE_MATCH);
    let mut res = match seen.and_then(|v| v.to_str().ok()) == Some(tag.as_str()) {
        true => StatusCode::NOT_MODIFIED.into_response(),
        false => {
            let v = json!({ "revision": live.version, "book": live.doc.book });
            let mut r = js(StatusCode::OK, &v);
            r.headers_mut().remove(header::CACHE_CONTROL);
            r
        }
    };
    let h = res.headers_mut();
    let cache = HeaderValue::from_static("public, max-age=60, must-revalidate");
    h.insert(header::CACHE_CONTROL, cache);
    if let Ok(v) = HeaderValue::from_str(&tag) {
        h.insert(header::ETAG, v);
    }
    res
}

async fn quote(State(s): State<St>, req: Request) -> Response {
    if let Err(ms) = s.host.throttle(&req) {
        let mut res = error(StatusCode::TOO_MANY_REQUESTS, "rate_limited");
        let secs = ms.div_ceil(1000).max(1).to_string();
        if let Ok(v) = HeaderValue::from_str(&secs) {
            res.headers_mut().insert(header::RETRY_AFTER, v);
        }
        return res;
    }
    let Ok(body) = to_bytes(req.into_body(), MAX_BODY).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    };
    let live = match s.books.live() {
        Ok(Some(l)) => l,
        Ok(None) => return error(StatusCode::NOT_FOUND, "pricing.no_book"),
        Err(_) => return StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    };
    match live.doc.quote_json(&body, s.host.now_ms()) {
        Ok(q) => js(
            StatusCode::OK,
            &json!({ "revision": live.version, "quote": q }),
        ),
        Err(r) if r.0 == lilith_pricing::codes::INVARIANT => {
            error(StatusCode::INTERNAL_SERVER_ERROR, r.0)
        }
        Err(r) => error(StatusCode::UNPROCESSABLE_ENTITY, r.0),
    }
}

/// The public book and quote routes.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/book", get(book))
        .route("/quote", post(quote))
        .with_state(st)
}
