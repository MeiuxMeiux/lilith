//! Staff routes (`runs.manage`): settings, templates + generate, run edits, moves and bulk
//! edits (preview or apply), rain check ([`crate::Runs::rain_check_trip`]: credits, notices),
//! pickup stops (default + per run, one notice per guardian). Money routes:
//! [`crate::web_money`]; the board: [`crate::web_board`].

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;

use crate::moves::Move;
use crate::raincheck::RainAsk;
use crate::run::Edit;
use crate::sched::Template;
use crate::stops::StopIn;
use crate::web::{gate, out, val, St, MANAGE, R};

#[path = "web_cal.rs"]
mod cal;

pub(crate) fn router() -> Router<St> {
    Router::new()
        .merge(crate::web_money::router())
        .merge(crate::web_prices::router())
        .merge(crate::web_board::router())
        .merge(cal::router())
        .route("/api/admin/config", get(cfg))
        .route("/api/admin/config/{key}", put(set_cfg))
        .route("/api/admin/templates", post(tpl))
        .route("/api/admin/templates/{id}/generate", post(generate))
        .route("/api/admin/templates/{id}/bulk", post(bulk))
        .route("/api/admin/runs/{id}", put(edit))
        .route("/api/admin/runs/{id}/move", post(mv))
        .route("/api/admin/runs/{id}/rain-check", post(rain))
        .route("/api/admin/stops", get(stops).put(default_stop))
        .route("/api/admin/runs/{id}/stop", put(run_stop))
}

pub(crate) fn admin<T>(st: &St, h: &HeaderMap, f: impl FnOnce(&str) -> R<T>) -> R<T> {
    gate(st, h, MANAGE).and_then(|who| f(&who))
}

async fn cfg(State(st): State<St>, h: HeaderMap) -> Response {
    out(admin(&st, &h, |_| val(st.0.config())))
}

#[derive(Deserialize)]
struct V {
    value: String,
}

async fn set_cfg(
    State(st): State<St>,
    h: HeaderMap,
    Path(k): Path<String>,
    Json(v): Json<V>,
) -> Response {
    out(admin(&st, &h, |_| val(st.0.set_config(&k, &v.value))))
}

async fn tpl(State(st): State<St>, h: HeaderMap, Json(t): Json<Template>) -> Response {
    out(admin(&st, &h, |_| val(st.0.add_template(&t))))
}

async fn generate(State(st): State<St>, h: HeaderMap, Path(id): Path<String>) -> Response {
    out(admin(&st, &h, |_| val(st.0.generate(&id))))
}

#[derive(Deserialize)]
struct MoveReq {
    #[serde(flatten)]
    m: Move,
    #[serde(default)]
    apply: bool,
    #[serde(default)]
    from_ms: i64,
}

async fn bulk(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<MoveReq>,
) -> Response {
    out(admin(&st, &h, |_| {
        val(st.0.bulk_edit(&id, b.from_ms, &b.m, b.apply))
    }))
}

async fn mv(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(b): Json<MoveReq>,
) -> Response {
    out(admin(&st, &h, |_| val(st.0.move_run(&id, &b.m, b.apply))))
}

async fn edit(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(e): Json<Edit>,
) -> Response {
    out(admin(&st, &h, |_| val(st.0.edit_run(&id, &e))))
}

/// Body optional (empty = no preview, no notices); parsed only after the perm check.
async fn rain(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> Response {
    out(admin(&st, &h, |who| {
        let a: RainAsk = match body.is_empty() {
            true => RainAsk::default(),
            false => serde_json::from_slice(&body)
                .map_err(|_| (axum::http::StatusCode::BAD_REQUEST, "bad_body"))?,
        };
        val(st.0.rain_check_trip(&id, &a, who))
    }))
}

#[derive(Deserialize)]
struct Of {
    run: Option<String>,
}

async fn stops(State(st): State<St>, h: HeaderMap, Query(q): Query<Of>) -> Response {
    out(admin(&st, &h, |_| val(st.0.stop_history(q.run.as_deref()))))
}

async fn default_stop(State(st): State<St>, h: HeaderMap, Json(s): Json<StopIn>) -> Response {
    out(admin(&st, &h, |who| val(st.0.set_default_stop(who, &s))))
}

/// `null` clears the run's own stop (back to the default).
async fn run_stop(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(s): Json<Option<StopIn>>,
) -> Response {
    out(admin(&st, &h, |who| {
        val(st.0.set_run_stop(&id, who, s.as_ref()))
    }))
}
