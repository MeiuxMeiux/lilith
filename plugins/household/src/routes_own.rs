//! Guardian routes (`household.own`): the portal contract in ui/site-islands/household-api.js.

use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{delete, get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::kids::NewKid;
use crate::model::MAX_PHOTO;
use crate::routes::{fail, gate, out, St, OWN};

pub(crate) fn router() -> Router<St> {
    let photo = DefaultBodyLimit::max(MAX_PHOTO + 1);
    Router::new()
        .route("/api/me", get(me))
        .route("/api/export", get(export))
        .route("/api/delete-request", post(delete_request))
        .route("/api/dependents", post(add_kid))
        .route("/api/dependents/{id}/notes", put(notes))
        .route("/api/dependents/{id}/photo", post(kid_photo).layer(photo))
        .route("/api/contacts", post(add_contact))
        .route("/api/contacts/{id}", delete(remove_contact))
        .route("/api/pickups", post(add_pickup))
        .route("/api/pickups/{id}/photo", post(pickup_photo).layer(photo))
        .route("/api/pickups/{id}/revoke", post(revoke))
}

async fn me(State(st): State<St>, head: HeaderMap) -> Response {
    out(gate(&st, &head, OWN).and_then(|g| st.0.me(&g).map_err(fail)))
}

async fn export(State(st): State<St>, head: HeaderMap) -> Response {
    out(gate(&st, &head, OWN).and_then(|g| st.0.export(&g).map_err(fail)))
}

async fn delete_request(State(st): State<St>, head: HeaderMap) -> Response {
    out(gate(&st, &head, OWN)
        .and_then(|g| st.0.request_delete(&g).map_err(fail))
        .map(|id| json!({ "ok": true, "id": id })))
}

async fn add_kid(State(st): State<St>, head: HeaderMap, Json(b): Json<NewKid>) -> Response {
    out(gate(&st, &head, OWN)
        .and_then(|g| st.0.add_kid(&g, &b).map_err(fail))
        .map(|id| json!({ "id": id })))
}

#[derive(Deserialize)]
struct Notes {
    notes: String,
}

async fn notes(
    State(st): State<St>,
    head: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Notes>,
) -> Response {
    out(gate(&st, &head, OWN)
        .and_then(|g| st.0.set_notes(&g, &id, &b.notes).map_err(fail))
        .map(|()| json!({ "ok": true })))
}

#[derive(Deserialize)]
struct Consent {
    consent: Option<String>,
}

async fn kid_photo(
    State(st): State<St>,
    head: HeaderMap,
    Path(id): Path<String>,
    Query(q): Query<Consent>,
    body: Bytes,
) -> Response {
    let consent = q.consent.as_deref() == Some("1");
    out(gate(&st, &head, OWN)
        .and_then(|g| st.0.kid_photo(&g, &id, consent, &body).map_err(fail))
        .map(|()| json!({ "ok": true })))
}

#[derive(Deserialize)]
struct NewContact {
    name: String,
    phone: String,
    relation: String,
}

async fn add_contact(State(st): State<St>, head: HeaderMap, Json(b): Json<NewContact>) -> Response {
    out(gate(&st, &head, OWN)
        .and_then(|g| {
            st.0.add_contact(&g, &b.name, &b.phone, &b.relation)
                .map_err(fail)
        })
        .map(|id| json!({ "id": id })))
}

async fn remove_contact(State(st): State<St>, head: HeaderMap, Path(id): Path<String>) -> Response {
    out(gate(&st, &head, OWN)
        .and_then(|g| st.0.remove_contact(&g, &id).map_err(fail))
        .map(|()| json!({ "ok": true })))
}

#[derive(Deserialize)]
struct NewPickup {
    name: String,
    relation: String,
}

async fn add_pickup(State(st): State<St>, head: HeaderMap, Json(b): Json<NewPickup>) -> Response {
    out(gate(&st, &head, OWN)
        .and_then(|g| st.0.add_pickup(&g, &b.name, &b.relation).map_err(fail))
        .map(|(id, code)| json!({ "id": id, "code": code })))
}

async fn pickup_photo(
    State(st): State<St>,
    head: HeaderMap,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    out(gate(&st, &head, OWN)
        .and_then(|g| st.0.pickup_photo(&g, &id, &body).map_err(fail))
        .map(|()| json!({ "ok": true })))
}

async fn revoke(State(st): State<St>, head: HeaderMap, Path(id): Path<String>) -> Response {
    out(gate(&st, &head, OWN)
        .and_then(|g| st.0.revoke_pickup(&g, &id).map_err(fail))
        .map(|()| json!({ "ok": true })))
}
