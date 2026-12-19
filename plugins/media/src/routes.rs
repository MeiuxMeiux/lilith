//! Routes (mounted under `/p/media`). Public: `GET /{id}/{variant}`, immutable, only for
//! items a published owner uses. Staff (session, CSRF on writes, RBAC read live):
//! `GET /items`, `GET /items/{id}`, `POST /upload?<meta>` (raw body), `POST /items/{id}/meta`,
//! `GET /items/{id}/preview/{variant}` (any live item, `private, no-store`; preview.rs),
//! retire / restore / retired list / bulk retire (media.manage; retire.rs).

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;

use crate::host::{Host, MANAGE_PERM, UPLOAD_PERM};
use crate::{Error, Library, Meta};

/// Immutable: an item's bytes never change (a replacement is a new item).
pub const CACHE: &str = "public, max-age=31536000, immutable";
/// Served SVG and every other object: nothing may run or load.
pub const CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; sandbox";

#[derive(Clone)]
pub(crate) struct St {
    pub(crate) lib: Library,
    pub(crate) host: Arc<dyn Host>,
}

pub(crate) fn fail(e: &Error) -> Response {
    let code = match e {
        Error::NotFound => StatusCode::NOT_FOUND,
        Error::InUse(_) => StatusCode::CONFLICT,
        Error::TooLarge { .. } | Error::Media(lilith_media::MediaError::TooLarge { .. }) => {
            StatusCode::PAYLOAD_TOO_LARGE
        }
        Error::Store(_) | Error::Storage(_) | Error::Join(_) => StatusCode::INTERNAL_SERVER_ERROR,
        _ => StatusCode::UNPROCESSABLE_ENTITY,
    };
    (code, Json(json!({ "error": e.code() }))).into_response()
}

/// The caller id if signed in, holding `perm`, and (for writes) CSRF-valid.
pub(crate) fn gate(s: &St, h: &HeaderMap, perm: &str, write: bool) -> Result<String, StatusCode> {
    let c = s.host.who(h).ok_or(StatusCode::UNAUTHORIZED)?;
    if write && !c.csrf_ok {
        return Err(StatusCode::FORBIDDEN);
    }
    if !s.host.can(&c.id, perm) {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(c.id)
}

pub(crate) async fn blocking<T: Send + 'static>(
    f: impl FnOnce() -> crate::Result<T> + Send + 'static,
) -> crate::Result<T> {
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| Error::Join(e.to_string()))?
}

async fn public(State(s): State<St>, Path((id, v)): Path<(String, String)>) -> Response {
    match blocking(move || s.lib.public(&id, &v)).await {
        Ok((mime, bytes)) => (
            [
                (header::CONTENT_TYPE, mime),
                (header::CACHE_CONTROL, CACHE.into()),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff".into()),
                (header::CONTENT_SECURITY_POLICY, CSP.into()),
            ],
            bytes,
        )
            .into_response(),
        Err(e) => fail(&e),
    }
}

async fn list(State(s): State<St>, head: HeaderMap) -> Response {
    if let Err(r) = gate(&s, &head, UPLOAD_PERM, false) {
        return r.into_response();
    }
    match s.lib.list() {
        Ok(items) => Json(json!({ "items": items })).into_response(),
        Err(e) => fail(&e),
    }
}

async fn one(State(s): State<St>, head: HeaderMap, Path(id): Path<String>) -> Response {
    if let Err(r) = gate(&s, &head, UPLOAD_PERM, false) {
        return r.into_response();
    }
    let r = s.lib.get(&id).and_then(|item| {
        let uses: Vec<_> = s
            .lib
            .uses(&id)?
            .into_iter()
            .map(|(o, p)| json!({"owner": o, "published": p}))
            .collect();
        Ok(json!({ "item": item, "variants": s.lib.variants(&id)?, "uses": uses }))
    });
    r.map_or_else(|e| fail(&e), |v| Json(v).into_response())
}

async fn upload(
    State(s): State<St>,
    head: HeaderMap,
    Query(m): Query<Meta>,
    body: Bytes,
) -> Response {
    let actor = match gate(&s, &head, UPLOAD_PERM, true) {
        Ok(a) => a,
        Err(r) => return r.into_response(),
    };
    match blocking(move || s.lib.upload(&body, &m, &actor)).await {
        Ok(id) => (StatusCode::CREATED, Json(json!({ "id": id }))).into_response(),
        Err(e) => fail(&e),
    }
}

async fn meta(
    State(s): State<St>,
    head: HeaderMap,
    Path(id): Path<String>,
    Json(m): Json<Meta>,
) -> Response {
    if let Err(r) = gate(&s, &head, MANAGE_PERM, true) {
        return r.into_response();
    }
    match s.lib.set_meta(&id, &m) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => fail(&e),
    }
}

/// Every route over a library and its host.
pub fn router(lib: Library, host: Arc<dyn Host>) -> Router {
    let c = lib.caps;
    let cap = c.image.max_bytes.max(c.audio).max(c.file).max(c.svg);
    Router::new()
        .route("/{id}/{variant}", get(public))
        .route("/items", get(list))
        .route("/items/{id}", get(one))
        .route("/items/{id}/meta", post(meta))
        .route("/items/{id}/preview/{variant}", get(crate::preview::serve))
        .merge(crate::retire_web::routes())
        .route("/upload", post(upload).layer(DefaultBodyLimit::max(cap)))
        .with_state(St { lib, host })
}
