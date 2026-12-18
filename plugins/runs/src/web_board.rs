//! Board routes (`runs.manage`): the board (filters), its CSV, single and bulk check
//! toggles, bulk confirm through the checks gate. Staff confirm, override and the check
//! editor: [`crate::web_board_edit`].

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::board::Filter;
use crate::model::Error;
use crate::web::{fail, out, val, St};
use crate::web_admin::admin;
use crate::web_board_io as io;

pub(crate) fn router() -> Router<St> {
    Router::new()
        .merge(crate::web_board_edit::router())
        .route("/api/admin/runs/{id}/board", get(board))
        .route("/api/admin/runs/{id}/board.csv", get(csv))
        .route("/api/admin/runs/{id}/board/bulk", post(bulk))
        .route("/api/admin/runs/{id}/board/confirm", post(bulk_confirm))
        .route("/api/admin/seats/{id}/checks/{check}", post(toggle))
}

async fn board(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(f): Query<Filter>,
) -> Response {
    out(admin(&st, &h, |_| val(io::board(&st.0, &id, &f))))
}

async fn csv(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Query(f): Query<Filter>,
) -> Response {
    match admin(&st, &h, |_| st.0.board_csv(&id, &f).map_err(fail)) {
        Ok(t) => {
            let disp = format!("attachment; filename=\"board-{}.csv\"", io::slug(&id, &[]));
            let head = [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
                (header::CONTENT_DISPOSITION, disp),
                (header::CACHE_CONTROL, "no-store".into()),
            ];
            (head, t).into_response()
        }
        Err(e) => out(Err(e)),
    }
}

#[derive(Deserialize)]
struct Ok_ {
    ok: bool,
}

async fn toggle(
    State(st): State<St>,
    h: HeaderMap,
    Path((id, check)): Path<(String, String)>,
    Json(b): Json<Ok_>,
) -> Response {
    out(admin(&st, &h, |who| {
        val(st
            .0
            .set_check(&id, &check, b.ok, "", who)
            .and_then(|_| io::one(&st.0, &id)))
    }))
}

#[derive(Deserialize)]
struct Bulk {
    seats: Vec<String>,
    #[serde(default)]
    check: String,
    #[serde(default)]
    ok: bool,
}

/// Every seat must be on `run` (422) and the check must exist (404) before any write.
fn on_run(st: &St, run: &str, b: &Bulk) -> Result<(), (StatusCode, &'static str)> {
    let ids: Vec<String> =
        st.0.board(run)
            .map_err(fail)?
            .into_iter()
            .map(|s| s.id)
            .collect();
    if b.seats.is_empty() || b.seats.len() > 500 || !b.seats.iter().all(|s| ids.contains(s)) {
        return Err((StatusCode::UNPROCESSABLE_ENTITY, "invalid"));
    }
    Ok(())
}

async fn bulk(
    State(st): State<St>,
    h: HeaderMap,
    Path(run): Path<String>,
    Json(b): Json<Bulk>,
) -> Response {
    out(admin(&st, &h, |who| {
        on_run(&st, &run, &b)?;
        if !st.0.checks().map_err(fail)?.iter().any(|c| c.id == b.check) {
            return Err(fail(Error::Unknown));
        }
        let res = st.0.bulk_check(&b.seats, &b.check, b.ok, who);
        let failed: Vec<&String> = res.iter().filter(|r| r.1.is_err()).map(|r| &r.0).collect();
        let rows = io::rows(&st.0, &run, &Filter::default(), Some(&b.seats)).map_err(fail)?;
        Ok(json!({ "ok": true, "data": { "rows": rows, "failed": failed } }))
    }))
}

async fn bulk_confirm(
    State(st): State<St>,
    h: HeaderMap,
    Path(run): Path<String>,
    Json(b): Json<Bulk>,
) -> Response {
    out(admin(&st, &h, |who| {
        on_run(&st, &run, &b)?;
        let results: Vec<Value> =
            st.0.bulk_confirm(&b.seats, who)
                .into_iter()
                .map(|(seat, r)| match r {
                    Ok(s) => json!({ "seat": seat, "ok": true, "state": s.state }),
                    Err(e) => {
                        let unmet = if let Error::Gate(n) = &e {
                            n.clone()
                        } else {
                            vec![]
                        };
                        json!({ "seat": seat, "ok": false, "error": e.word(), "unmet": unmet })
                    }
                })
                .collect();
        Ok(json!({ "ok": true, "data": { "results": results } }))
    }))
}
