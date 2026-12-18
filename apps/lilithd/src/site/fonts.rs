//! DS-42 route: `GET /assets/skin/{id}/{file}` = a font a product pack ships (`[[font]]`),
//! `font/woff2`, or an `[art]` image (DD-42) with its own mime; immutable (the sheet's URL carries a content version). Anything the pack's
//! manifest does not list, an unknown id or a climbing name is a plain 404.
use axum::extract::Path;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};

pub(super) async fn serve(Path((id, file)): Path<(String, String)>) -> Response {
    match crate::skin::fonts::file(&id, &file) {
        Some((bytes, mime)) => (
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
            ],
            bytes,
        )
            .into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
