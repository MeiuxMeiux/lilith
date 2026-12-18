//! BETA-UP-03 (U7): `GET /fonts/{file}` serves from the `fonts` row, never a bare file.

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_store::Result;

use super::db::hex;
use crate::state::{err, internal, AppState};

/// `GET /fonts/{file}`: only a name with a row is served, and only when the bytes on
/// disk still hash to the row's sha256; anything else is 404.
pub async fn serve(State(st): State<AppState>, Path(file): Path<String>) -> Response {
    let row: Result<Option<(String,)>> = st
        .store
        .read(|c| c.opt("SELECT sha256 FROM fonts WHERE name = ?1", [file.as_str()]));
    let sha = match row {
        Ok(Some((sha,))) => sha,
        Ok(None) => return err(StatusCode::NOT_FOUND, "not_found"),
        Err(e) => return internal(e),
    };
    let Ok(bytes) = std::fs::read(st.data.join("fonts").join(&file)) else {
        return err(StatusCode::NOT_FOUND, "not_found");
    };
    if hex(&bytes) != sha {
        return err(StatusCode::NOT_FOUND, "not_found");
    }
    let h = [
        (header::CONTENT_TYPE, "font/woff2"),
        (header::CACHE_CONTROL, "public, max-age=31536000, immutable"),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
    ];
    (h, bytes).into_response()
}
