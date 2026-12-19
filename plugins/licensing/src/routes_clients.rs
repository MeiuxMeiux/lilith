//! `/p/licensing/admin/clients*` (Y16-01). Same gate as the keys API: a session, the live
//! permission (and CSRF off GET, from the kernel) before any body is read, so a member
//! gets 403, never a 400 naming fields. Client names appear in these answers only.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Extension, Router};
use serde_json::{json, Value};

use crate::clients::{Clients, NewClient, CHANNELS};
use crate::routes::{fail, first, no_store, Actor, Gate, Host};
use crate::Error;

pub const VIEW: &str = "licensing.clients.view";
pub const MANAGE: &str = "licensing.clients.manage";

pub fn router(clients: Clients, host: Arc<dyn Host>) -> Router {
    let gate = |perm| from_fn_with_state::<_, Gate, _>((host.clone(), perm, false), first);
    let view = Router::new()
        .route("/admin/clients", get(list))
        .route("/admin/clients/{id}", get(detail))
        .route_layer(gate(VIEW));
    let manage = Router::new()
        .route("/admin/clients", post(create))
        .route("/admin/clients/{id}", post(edit))
        .route_layer(gate(MANAGE));
    view.merge(manage).with_state(clients)
}

fn out(r: Result<Value, Error>) -> Response {
    match r {
        Ok(v) => no_store(StatusCode::OK, v),
        Err(Error::Invalid(m)) => fail(StatusCode::BAD_REQUEST, m),
        Err(Error::UnknownClient) => fail(StatusCode::NOT_FOUND, "not_found"),
        Err(Error::UnknownKey) => fail(StatusCode::BAD_REQUEST, "unknown_licence"),
        Err(_) => fail(StatusCode::INTERNAL_SERVER_ERROR, "store"),
    }
}

fn form(body: &Bytes) -> Option<NewClient> {
    serde_json::from_slice(body).ok()
}

async fn list(State(c): State<Clients>) -> Response {
    out(c
        .list()
        .map(|list| json!({"clients": list, "channels": CHANNELS})))
}

async fn detail(State(c): State<Clients>, Path(id): Path<String>) -> Response {
    out(c
        .detail(&id)
        .map(|(client, activity)| json!({"client": client, "activity": activity})))
}

async fn create(
    State(c): State<Clients>,
    Extension(Actor(who)): Extension<Actor>,
    body: Bytes,
) -> Response {
    let Some(n) = form(&body) else {
        return fail(StatusCode::BAD_REQUEST, "body");
    };
    out(c
        .create(&who, &n)
        .map(|id| json!({"ok": true, "client_id": id})))
}

async fn edit(
    State(c): State<Clients>,
    Extension(Actor(who)): Extension<Actor>,
    Path(id): Path<String>,
    body: Bytes,
) -> Response {
    let Some(n) = form(&body) else {
        return fail(StatusCode::BAD_REQUEST, "body");
    };
    out(c
        .edit(&who, &id, &n)
        .map(|()| json!({"ok": true, "client_id": id})))
}
