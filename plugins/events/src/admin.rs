//! Admin API under `/p/events/admin`. The kernel gate already demands a session (and
//! CSRF on non-GET) for every non-public route; each handler adds the live permission
//! check. Only these routes ever carry `notes_private` or a draft.

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;

use crate::model::Input;
use crate::routes::St;
use crate::venue::Venue;
use crate::Error;

/// Create and edit events, read venues (admin, editor).
pub const EDIT: &str = "events.edit";
/// Create and edit venues (admin).
pub const MANAGE: &str = "events.manage";

const PRIVATE: [(header::HeaderName, &str); 1] = [(header::CACHE_CONTROL, "no-store")];

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route("/admin/events", get(all).post(create))
        .route("/admin/events/{id}", get(one).post(update))
        .route("/admin/venues", get(venues).post(add_venue))
        .route("/admin/venues/{id}", post(edit_venue))
}

/// The caller's id when they hold `perm`; else the refusal to send.
fn allowed(st: &St, head: &HeaderMap, perm: &str) -> Result<String, StatusCode> {
    match st.1.who(head) {
        Some(id) if st.1.can(&id, perm) => Ok(id),
        Some(_) => Err(StatusCode::FORBIDDEN),
        None => Err(StatusCode::UNAUTHORIZED),
    }
}

fn fail(e: &Error) -> Response {
    match e {
        Error::Bad(why) => (StatusCode::BAD_REQUEST, Json(json!({ "error": why }))).into_response(),
        Error::Store(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

fn reply<T: serde::Serialize>(r: crate::Result<T>) -> Response {
    match r {
        Ok(v) => (PRIVATE, Json(v)).into_response(),
        Err(e) => fail(&e),
    }
}

async fn all(State(st): State<St>, head: HeaderMap) -> Response {
    if let Err(r) = allowed(&st, &head, EDIT) {
        return r.into_response();
    }
    reply(st.0.all().map(|events| json!({ "events": events })))
}

async fn one(State(st): State<St>, head: HeaderMap, Path(id): Path<String>) -> Response {
    if let Err(r) = allowed(&st, &head, EDIT) {
        return r.into_response();
    }
    match st.0.get(&id) {
        Ok(Some(e)) => (PRIVATE, Json(json!({ "event": e }))).into_response(),
        Ok(None) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => fail(&e),
    }
}

async fn create(State(st): State<St>, head: HeaderMap, Json(b): Json<Input>) -> Response {
    match allowed(&st, &head, EDIT) {
        Ok(actor) => reply(st.0.create(&actor, &b).map(|id| json!({ "id": id }))),
        Err(r) => r.into_response(),
    }
}

async fn update(
    State(st): State<St>,
    head: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Input>,
) -> Response {
    let actor = match allowed(&st, &head, EDIT) {
        Ok(a) => a,
        Err(r) => return r.into_response(),
    };
    match st.0.update(&actor, &id, &b) {
        Ok(true) => (PRIVATE, Json(json!({ "id": id }))).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => fail(&e),
    }
}

async fn venues(State(st): State<St>, head: HeaderMap) -> Response {
    if let Err(r) = allowed(&st, &head, EDIT) {
        return r.into_response();
    }
    reply(st.0.venues().map(|v| json!({ "venues": v })))
}

async fn add_venue(State(st): State<St>, head: HeaderMap, Json(v): Json<Venue>) -> Response {
    match allowed(&st, &head, MANAGE) {
        Ok(actor) => reply(st.0.add_venue(&actor, &v).map(|id| json!({ "id": id }))),
        Err(r) => r.into_response(),
    }
}

async fn edit_venue(
    State(st): State<St>,
    head: HeaderMap,
    Path(id): Path<String>,
    Json(v): Json<Venue>,
) -> Response {
    let actor = match allowed(&st, &head, MANAGE) {
        Ok(a) => a,
        Err(r) => return r.into_response(),
    };
    match st.0.update_venue(&actor, &id, &v) {
        Ok(true) => (PRIVATE, Json(json!({ "id": id }))).into_response(),
        Ok(false) => StatusCode::NOT_FOUND.into_response(),
        Err(e) => fail(&e),
    }
}
