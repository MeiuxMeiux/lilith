//! Staff calendar routes (`runs.manage`): `GET /api/admin/runs?from&to` (local days,
//! `YYYY-MM-DD`, inclusive) -> `{ runs }`, `GET /api/admin/templates` -> `{ templates }`,
//! `PUT /api/admin/templates/{id}` (a [`Template`]) -> `{ id, runs }` (runs generated).

use axum::extract::rejection::QueryRejection;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use super::admin;
use crate::sched::Template;
use crate::web::{out, val, St};

#[path = "tpl_edit.rs"]
mod tpl_edit;
#[path = "tpl_read.rs"]
pub mod tpl_read;

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route("/api/admin/runs", get(list))
        .route("/api/admin/templates", get(templates))
        .route("/api/admin/templates/{id}", put(edit))
}

#[derive(Deserialize)]
struct Span {
    from: String,
    to: String,
}

async fn list(
    State(st): State<St>,
    h: HeaderMap,
    q: Result<Query<Span>, QueryRejection>,
) -> Response {
    out(admin(&st, &h, |_| {
        let Ok(Query(q)) = q else {
            return Err((axum::http::StatusCode::BAD_REQUEST, "bad_query"));
        };
        val(st
            .0
            .calendar(&q.from, &q.to)
            .map(|runs| json!({ "runs": runs })))
    }))
}

async fn templates(State(st): State<St>, h: HeaderMap) -> Response {
    out(admin(&st, &h, |_| {
        val(st.0.templates().map(|t| json!({ "templates": t })))
    }))
}

async fn edit(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(t): Json<Template>,
) -> Response {
    out(admin(&st, &h, |_| {
        let made = st.0.update_template(&id, &t);
        val(made.map(|r| json!({ "id": id, "runs": r.len() })))
    }))
}
