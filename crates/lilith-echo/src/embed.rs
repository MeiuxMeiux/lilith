//! The embed route: the only response that may be framed. It shows a registered card
//! linking back to its page, and carries a kernel [`FrameAncestors`] extension built from
//! the configured list (default `'self'`); every other route keeps `'none'`.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_kernel::http::FrameAncestors;

use crate::card::esc;
use crate::cards::OG_PREFIX;
use crate::Echo;

/// The default framing list.
pub const DEFAULT_ANCESTORS: &[&str] = &["'self'"];

/// The card page for `hash`: static HTML, no script, no inline style.
pub fn html(e: &Echo, hash: &str) -> Option<String> {
    let c = e.cards.input(hash)?;
    let href = format!("{}{}", e.origin, c.path);
    Some(format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">\
         <title>{t}</title></head><body><a href=\"{h}\" target=\"_top\" rel=\"noopener\">\
         <img src=\"{OG_PREFIX}{hash}.png\" alt=\"{t}\" width=\"1200\" height=\"630\"></a>\
         </body></html>",
        t = esc(&c.title),
        h = esc(&href),
    ))
}

pub async fn page(State(e): State<Arc<Echo>>, Path(hash): Path<String>) -> Response {
    let Some(body) = html(&e, &hash) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let mut res = ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], body).into_response();
    res.extensions_mut().insert(e.frame.clone());
    res
}

/// A validated list, or the default when `sources` is refused.
pub fn ancestors<S: AsRef<str>>(sources: &[S]) -> FrameAncestors {
    FrameAncestors::new(sources)
        .or_else(|| FrameAncestors::new(DEFAULT_ANCESTORS))
        .expect("'self' is a valid source")
}
