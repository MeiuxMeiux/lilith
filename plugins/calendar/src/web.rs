//! Routes under `/p/calendar`: `GET /ping` and the private feed `GET /feed/<token>.ics`.
//! An unknown or rotated token is a plain 404 (no hint which part was wrong).

use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use crate::store::Calendar;

/// The ping route alone (contract probe; the unwired plugin).
pub fn ping() -> Router {
    Router::new().route("/ping", get(|| async { "calendar" }))
}

/// Ping plus the feed over `cal`.
pub fn router(cal: Calendar) -> Router {
    let feed = Router::new()
        .route("/feed/{file}", get(feed))
        .with_state(cal);
    ping().merge(feed)
}

async fn feed(State(cal): State<Calendar>, Path(file): Path<String>) -> Response {
    let Some(token) = file.strip_suffix(".ics") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    match cal.feed(token) {
        Ok(Some(body)) => (
            [
                (header::CONTENT_TYPE, "text/calendar; charset=utf-8"),
                (header::CACHE_CONTROL, "private, no-store"),
                (header::REFERRER_POLICY, "no-referrer"),
            ],
            body,
        )
            .into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(_) => StatusCode::SERVICE_UNAVAILABLE.into_response(),
    }
}
