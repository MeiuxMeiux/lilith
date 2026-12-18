//! Public routes (mounted under `/p/roadmap`): page, tag pages, JSON Feed, JSON API
//! and rate-limited search. Voting needs the signed-in member, so the host wires it
//! through its session layer to [`Board::vote`]; no anonymous vote route exists.

use axum::extract::{Path, RawQuery, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use crate::board::{Board, Result};

const HTML: &str = "text/html; charset=utf-8";
const JSON: &str = "application/json";

fn reply(kind: &'static str, r: Result<String>) -> Response {
    match r {
        Ok(body) => ([(header::CONTENT_TYPE, kind)], body).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// Percent-decode one query value (`+` is a space); invalid UTF-8 is replaced.
pub fn decode(v: &str) -> String {
    let b = v.as_bytes();
    let (mut out, mut i) = (Vec::with_capacity(b.len()), 0);
    while i < b.len() {
        let hex = b
            .get(i + 1..i + 3)
            .and_then(|h| std::str::from_utf8(h).ok());
        match (b[i], hex.and_then(|h| u8::from_str_radix(h, 16).ok())) {
            (b'%', Some(x)) => (out.push(x), i += 3).1,
            (b'+', _) => (out.push(b' '), i += 1).1,
            (c, _) => (out.push(c), i += 1).1,
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

async fn search(State(b): State<Board>, RawQuery(q): RawQuery) -> Response {
    if !b.admit_search() {
        return StatusCode::TOO_MANY_REQUESTS.into_response();
    }
    let q = q.unwrap_or_default();
    let term = q
        .split('&')
        .find_map(|kv| kv.strip_prefix("q="))
        .map(decode)
        .unwrap_or_default();
    let r = b
        .search(&term)
        .map(|hits| serde_json::json!({ "items": hits }).to_string());
    reply(JSON, r)
}

/// The public router over a board.
pub fn router(board: Board) -> Router {
    Router::new()
        .route(
            "/",
            get(|State(b): State<Board>| async move { reply(HTML, b.page()) }),
        )
        .route(
            "/tags/{tag}",
            get(|State(b): State<Board>, Path(t): Path<String>| async move {
                reply(HTML, b.tag_page(&t))
            }),
        )
        .route(
            "/feed.json",
            get(|State(b): State<Board>| async move {
                let r = b.feed().map(|v| v.to_string());
                reply("application/feed+json; charset=utf-8", r)
            }),
        )
        .route(
            "/api/items",
            get(
                |State(b): State<Board>| async move { reply(JSON, b.api().map(|v| v.to_string())) },
            ),
        )
        .route("/search", get(search))
        .with_state(board)
}
