//! REL-20: the plain files beside the downloads page: its stylesheet and the public
//! release keys (so anyone can check a download).

use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::state::AppState;

const CSS: &str = include_str!("style.css");

pub async fn css() -> Response {
    let h = [
        (header::CONTENT_TYPE, "text/css; charset=utf-8"),
        (header::CACHE_CONTROL, "no-cache"),
    ];
    (h, CSS).into_response()
}

/// REL-20: the public release keys, so anyone can check a download (404 while off).
pub async fn keys(State(st): State<AppState>) -> Response {
    let Some(text) = super::on(&st)
        .then(|| super::check::keys_text(&st.data))
        .flatten()
    else {
        return StatusCode::NOT_FOUND.into_response();
    };
    ([(header::CONTENT_TYPE, "text/plain; charset=utf-8")], text).into_response()
}
