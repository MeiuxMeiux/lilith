//! A2-07 routes on `/p/crew/api/*`: edit a member, archive and restore, and the rules.
//! Same contract as [`crate::web`]: permission checked before any body is read (GET needs
//! `crew.view`, writes `crew.manage`), again per handler; the signed-in id is logged as `by`.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::middleware::from_fn_with_state;
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;

use crate::rules::Rules;
use crate::web::{gate, out, perm_first, val, St, MANAGE, VIEW};
use crate::{Host, Roster};

pub fn router(r: Roster, host: Arc<dyn Host>) -> Router {
    Router::new()
        .route("/api/members/{id}", post(edit))
        .route("/api/members/{id}/archive", post(archive))
        .route("/api/members/{id}/restore", post(restore))
        .route("/api/rules", get(rules).put(set_rules))
        .route_layer(from_fn_with_state((r.clone(), host.clone()), perm_first))
        .with_state((r, host))
}

#[derive(Deserialize)]
struct Edit {
    name: String,
    tier: String,
    #[serde(default)]
    phone: String,
}

async fn edit(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<Edit>,
) -> Response {
    out(gate(&st, &h, MANAGE)
        .and_then(|by| val(st.0.edit_member(&id, &b.name, &b.tier, &b.phone, &by))))
}

async fn archive(State(st): State<St>, h: HeaderMap, Path(id): Path<String>) -> Response {
    out(gate(&st, &h, MANAGE).and_then(|by| val(st.0.archive(&id, true, &by))))
}

async fn restore(State(st): State<St>, h: HeaderMap, Path(id): Path<String>) -> Response {
    out(gate(&st, &h, MANAGE).and_then(|by| val(st.0.archive(&id, false, &by))))
}

async fn rules(State(st): State<St>, h: HeaderMap) -> Response {
    out(gate(&st, &h, VIEW).and_then(|_| val(st.0.rules())))
}

async fn set_rules(State(st): State<St>, h: HeaderMap, Json(b): Json<Rules>) -> Response {
    out(gate(&st, &h, MANAGE).and_then(|by| val(st.0.set_rules(&b, &by))))
}
