//! `/p/crew/api/*`, the DD-11 panel's contract (ui/admin/crew/src/api.js): bare JSON
//! bodies; errors are `{ error: <word> }`, a refused assignment is 409
//! `{ error: "not_assignable", why }`. Reads need `crew.view`, writes `crew.manage`: checked in
//! a route_layer before any body is read (R1: a member gets 403, never a 422), again per handler.

use std::sync::Arc;

use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, Method, StatusCode};
use axum::middleware::{from_fn_with_state, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::model::Error;
use crate::{Host, Roster};

pub const VIEW: &str = "crew.view";
pub const MANAGE: &str = "crew.manage";
pub(crate) type St = (Roster, Arc<dyn Host>);
pub(crate) type R = std::result::Result<Value, Response>;

pub fn router(r: Roster, host: Arc<dyn Host>) -> Router {
    Router::new()
        .route("/api/roster", get(roster))
        .route("/api/members", post(member))
        .route("/api/members/{id}/certs", post(cert))
        .route("/api/runs", get(runs))
        .route("/api/runs/{run}/crew", post(assign))
        .route("/api/runs/{run}/crew/{member}", delete(unassign))
        .route_layer(from_fn_with_state((r.clone(), host.clone()), perm_first))
        .with_state((r, host))
}

pub(crate) async fn perm_first(State(st): State<St>, req: Request, next: Next) -> Response {
    let perm = [MANAGE, VIEW][usize::from(req.method() == Method::GET)];
    match gate(&st, req.headers(), perm) {
        Ok(_) => next.run(req).await,
        Err(e) => e,
    }
}

fn reply(code: StatusCode, body: Value) -> Response {
    (code, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

pub(crate) fn out(r: R) -> Response {
    r.map_or_else(|e| e, |v| reply(StatusCode::OK, v))
}

fn fail(e: Error) -> Response {
    let code = match &e {
        Error::Invalid(_) => StatusCode::UNPROCESSABLE_ENTITY,
        Error::Unknown => StatusCode::NOT_FOUND,
        Error::NotAssignable(_) => StatusCode::CONFLICT,
        Error::Store(_) => StatusCode::INTERNAL_SERVER_ERROR,
    };
    let body = match &e {
        Error::NotAssignable(why) => json!({"error": e.word(), "why": why}),
        _ => json!({"error": e.word()}),
    };
    reply(code, body)
}

#[allow(clippy::result_large_err)] // a ready response, built once
pub(crate) fn gate(st: &St, head: &HeaderMap, perm: &str) -> std::result::Result<String, Response> {
    let who =
        st.1.who(head)
            .ok_or_else(|| reply(StatusCode::UNAUTHORIZED, json!({"error": "sign_in"})))?;
    if !st.1.can(&who, perm) {
        return Err(reply(StatusCode::FORBIDDEN, json!({"error": "forbidden"})));
    }
    Ok(who)
}

#[allow(clippy::result_large_err)]
pub(crate) fn val<T: serde::Serialize>(r: crate::Result<T>) -> R {
    r.map(|v| json!(v)).map_err(fail)
}

async fn roster(State(st): State<St>, h: HeaderMap) -> Response {
    out(gate(&st, &h, VIEW).and_then(|_| val(st.0.view())))
}

async fn runs(State(st): State<St>, h: HeaderMap) -> Response {
    out(gate(&st, &h, VIEW).and_then(|_| val(st.0.runs_view().map(|v| json!({"runs": v})))))
}

#[derive(Deserialize)]
struct NewMember {
    name: String,
    tier: String,
    #[serde(default)]
    phone: String,
    #[serde(default)]
    user: Option<String>,
}

async fn member(State(st): State<St>, h: HeaderMap, Json(b): Json<NewMember>) -> Response {
    out(gate(&st, &h, MANAGE).and_then(|_| {
        val(st
            .0
            .add_member(&b.name, &b.tier, &b.phone, b.user.as_deref()))
    }))
}

#[derive(Deserialize)]
struct NewCert {
    kind: String,
    expires: String,
}

async fn cert(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<NewCert>,
) -> Response {
    out(gate(&st, &h, MANAGE).and_then(|_| val(st.0.add_cert(&id, &b.kind, &b.expires))))
}

#[derive(Deserialize)]
struct Put {
    member: String,
    role: String,
}

async fn assign(
    State(st): State<St>,
    h: HeaderMap,
    Path(run): Path<String>,
    Json(b): Json<Put>,
) -> Response {
    out(gate(&st, &h, MANAGE).and_then(|_| {
        val(st
            .0
            .assign(&run, &b.member, &b.role)
            .map(|c| json!({"crew": c})))
    }))
}

async fn unassign(
    State(st): State<St>,
    h: HeaderMap,
    Path((run, m)): Path<(String, String)>,
) -> Response {
    out(gate(&st, &h, MANAGE).and_then(|_| val(st.0.unassign(&run, &m))))
}
