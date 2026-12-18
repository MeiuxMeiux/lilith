//! Routes (mounted under `/p/telemetry`, 404 while the plugin is disabled):
//! - `GET /schema`: public; exactly what a client may send, so it can show the user.
//! - `POST /ingest`: a [`Batch`]; replies `{accepted, rejected}`.
//! - `POST /forget`: `{"install_id": ".."}`; removes that install's rows only.
//!
//! Bodies are capped; no route reads or stores the peer address or headers.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;

use crate::ingest::{Batch, Error, Telemetry};
use crate::schema::Schema;

/// Max request body (a full batch of small events fits well under this).
pub const MAX_BODY: usize = 32 * 1024;

fn json(status: StatusCode, v: &impl serde::Serialize) -> Response {
    match serde_json::to_string(v) {
        Ok(s) => (status, [(header::CONTENT_TYPE, "application/json")], s).into_response(),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn fail(e: Error) -> Response {
    match e {
        Error::Bad(m) => json(StatusCode::BAD_REQUEST, &serde_json::json!({ "error": m })),
        Error::Store(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// `GET /schema` over a schema (mounted even without a store).
pub fn schema_router(schema: Schema) -> Router {
    let body = serde_json::to_string(&schema).unwrap_or_default();
    Router::new().route(
        "/schema",
        get(move || async move { ([(header::CONTENT_TYPE, "application/json")], body) }),
    )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Forget {
    install_id: String,
}

/// Ingest and forget over a telemetry handle.
pub fn router(t: Telemetry) -> Router {
    Router::new()
        .route(
            "/ingest",
            post(|State(t): State<Telemetry>, body: Bytes| async move {
                match serde_json::from_slice::<Batch>(&body) {
                    Ok(b) => t.ingest(&b).map_or_else(fail, |r| json(StatusCode::OK, &r)),
                    Err(_) => fail(Error::Bad("batch json")),
                }
            }),
        )
        .route(
            "/forget",
            post(|State(t): State<Telemetry>, body: Bytes| async move {
                match serde_json::from_slice::<Forget>(&body) {
                    Ok(f) => t.forget(&f.install_id).map_or_else(fail, |n| {
                        json(StatusCode::OK, &serde_json::json!({ "removed": n }))
                    }),
                    Err(_) => fail(Error::Bad("forget json")),
                }
            }),
        )
        .layer(DefaultBodyLimit::max(MAX_BODY))
        .with_state(t)
}
