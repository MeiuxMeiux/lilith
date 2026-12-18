//! Public routes (mounted under `/p/changelog`): the page and the "what's new" feed.
//! Both show published releases only. Regenerate, edit and publish are admin
//! actions the host wires behind its session layer; no public route writes.

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use crate::log::{Changelog, Result};

fn reply(kind: &'static str, r: Result<String>) -> Response {
    match r {
        Ok(body) => ([(header::CONTENT_TYPE, kind)], body).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The public router over a changelog.
pub fn router(log: Changelog) -> Router {
    Router::new()
        .route(
            "/",
            get(|State(l): State<Changelog>| async move {
                reply("text/html; charset=utf-8", l.page())
            }),
        )
        .route(
            "/whats-new.json",
            get(|State(l): State<Changelog>| async move {
                reply("application/json", l.whats_new().map(|v| v.to_string()))
            }),
        )
        .with_state(log)
}
