//! Static assets under `/assets/{file}`. Only content-hashed names are served, as
//! `<stem>.<hash>.<ext>` with an 8-64 char lowercase hex hash, and they are cached
//! forever (`immutable`). Unhashed names, odd characters and unknown types are 404.
//! The build step names the files; this server never lists the directory.
//! [`MemAssets`] adds files the process generates (a skin's CSS), under the same
//! hashed-name rule; they are checked before the directory.

use axum::{
    extract::{Path, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    routing::get,
    Router,
};
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};

const IMMUTABLE: &str = "public, max-age=31536000, immutable";

/// True for `<stem>.<hash>.<ext>`: stem `[a-z0-9_-]+`, hash 8-64 lowercase hex,
/// ext `[a-z0-9]+`. Rejects dots elsewhere, slashes and leading dots.
pub fn is_hashed_name(name: &str) -> bool {
    let parts: Vec<&str> = name.split('.').collect();
    let [stem, hash, ext] = parts.as_slice() else {
        return false;
    };
    let stem_ok = !stem.is_empty()
        && stem
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_');
    let hash_ok = (8..=64).contains(&hash.len())
        && hash
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
    let ext_ok = !ext.is_empty()
        && ext
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit());
    stem_ok && hash_ok && ext_ok
}

/// Content type by extension; `None` means the type is not served at all.
fn content_type(name: &str) -> Option<&'static str> {
    let ext = name.rsplit('.').next()?;
    Some(match ext {
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "wasm" => "application/wasm",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        "woff" => "font/woff",
        "txt" => "text/plain; charset=utf-8",
        _ => return None,
    })
}

/// In-memory assets by hashed file name; a name that fails [`is_hashed_name`] or has an
/// unserved type is never answered.
pub type MemAssets = BTreeMap<String, Arc<[u8]>>;

type Dir = Arc<(Option<PathBuf>, MemAssets)>;

/// The `/assets/{file}` route over `dir`, then the in-memory `mem` files.
pub fn router(dir: Option<PathBuf>, mem: MemAssets) -> Router {
    Router::new()
        .route("/assets/{file}", get(serve))
        .with_state(Arc::new((dir, mem)))
}

async fn serve(State(dir): State<Dir>, Path(file): Path<String>) -> Response {
    let not_found = || StatusCode::NOT_FOUND.into_response();
    if !is_hashed_name(&file) {
        return not_found();
    }
    let Some(ctype) = content_type(&file) else {
        return not_found();
    };
    let headers = [
        (header::CONTENT_TYPE, ctype),
        (header::CACHE_CONTROL, IMMUTABLE),
    ];
    if let Some(bytes) = dir.1.get(&file) {
        return (headers, bytes.to_vec()).into_response();
    }
    let Some(root) = dir.0.as_ref() else {
        return not_found();
    };
    match tokio::fs::read(root.join(&file)).await {
        Ok(bytes) => (headers, bytes).into_response(),
        Err(_) => not_found(),
    }
}
