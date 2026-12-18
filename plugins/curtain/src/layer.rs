//! The answers the host layer gives while the curtain is down: the teaser content page
//! in place of whatever was asked, the robots file, and the noindex / no-store marks.

use axum::body::Body;
use axum::extract::Request;
use axum::http::request::Parts;
use axum::http::{header, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::gate::{self, Lane, NOINDEX, ROBOTS};

fn text(code: StatusCode, body: &'static str) -> Response {
    let ct = [(header::CONTENT_TYPE, "text/plain; charset=utf-8")];
    (code, ct, body).into_response()
}

/// `/robots.txt`: disallow everything.
pub fn robots() -> Response {
    text(StatusCode::OK, ROBOTS)
}

/// Marks the teaser request the layer forwards, so the site renders it bare (no links
/// back into the curtained site).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Teaser;

/// The teaser page at `/{slug}` answered in place for GET/HEAD (the request keeps its
/// headers, so the page wears the visitor's look), 200 when the asked path is real and
/// 404 when it is not (no soft-404). Other methods, or a teaser page that is missing or
/// unpublished, get a bare 503.
pub async fn teaser(req: Request, next: Next, slug: &str) -> Response {
    let soon = || text(StatusCode::SERVICE_UNAVAILABLE, "Coming soon.\n");
    if req.method() != Method::GET && req.method() != Method::HEAD {
        return soon();
    }
    let Ok(uri) = format!("/{slug}").parse() else {
        return soon();
    };
    let (mut parts, body) = req.into_parts();
    let real = known(&parts, &next).await;
    parts.uri = uri;
    parts.extensions.insert(Teaser);
    let mut res = next.run(Request::from_parts(parts, body)).await;
    if !res.status().is_success() {
        return soon();
    }
    if !real {
        *res.status_mut() = StatusCode::NOT_FOUND;
    }
    res
}

/// Whether the asked path exists behind the curtain: `/`, or a plain path whose real answer (same
/// method, headers and extensions, body dropped unread) is not 404. Only its status leaves here.
async fn known(parts: &Parts, next: &Next) -> bool {
    match parts.uri.path() {
        "/" => return true, // the site's front door, even with only the teaser published
        p if !gate::plain(p) => return false,
        _ => {}
    }
    let mut probe = Request::new(Body::empty());
    *probe.method_mut() = parts.method.clone();
    *probe.uri_mut() = parts.uri.clone();
    *probe.headers_mut() = parts.headers.clone();
    *probe.extensions_mut() = parts.extensions.clone();
    next.clone().run(probe).await.status() != StatusCode::NOT_FOUND
}

/// Every answer: noindex. Curtained ones also: private, no-store, varies by cookie.
pub fn mark(res: &mut Response, lane: Lane) {
    let h = res.headers_mut();
    h.insert("x-robots-tag", HeaderValue::from_static(NOINDEX));
    if lane == Lane::Curtained {
        h.insert(
            header::CACHE_CONTROL,
            HeaderValue::from_static("private, no-store"),
        );
        h.append(header::VARY, HeaderValue::from_static("Cookie"));
    }
}
