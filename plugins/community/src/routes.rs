//! Public read route: `GET /p/community/thread/{node}` -> the thread as an HTML
//! fragment (skin-rendered). Off, unknown or malformed node ids all answer 404, so
//! the route does not reveal which nodes exist. Posting, edits and deletes are host
//! wired behind its session, CSRF and K1-09 layers.

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use crate::comments::{Comments, Error};

fn node_ok(n: &str) -> bool {
    (1..=64).contains(&n.len())
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

async fn thread(State(c): State<Comments>, Path(node): Path<String>) -> Response {
    if !node_ok(&node) {
        return StatusCode::NOT_FOUND.into_response();
    }
    match c.render(&node) {
        Ok(html) => ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], html).into_response(),
        Err(Error::Off | Error::NoNode(_)) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The community read routes over `c`.
pub fn router(c: Comments) -> Router {
    Router::new()
        .route("/thread/{node}", get(thread))
        .with_state(c)
}
