//! Report routes (staff, `runs.manage`):
//! GET /api/admin/reports                      -> { ok, data: { kinds } }
//! GET /api/admin/reports/{kind}?from&to       -> { ok, data: { cols, rows } }
//! GET /api/admin/reports/{kind}.csv?from&to   -> CSV (quoted, formula signs defused)

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde::Deserialize;
use serde_json::{json, Value};

use super::{window, Table, CREDITS, KINDS};
use crate::board_csv::cell;
use crate::web::{fail, out, St};
use crate::web_admin::admin;

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route("/api/admin/reports", get(kinds))
        .route("/api/admin/reports/{kind}", get(one))
}

#[derive(Deserialize)]
struct Win {
    from: Option<i64>,
    to: Option<i64>,
}

/// The table as CSV: header then rows, every cell through [`cell`].
pub fn csv(t: &Table) -> String {
    let line = |v: Vec<String>| v.iter().map(|c| cell(c)).collect::<Vec<_>>().join(",") + "\n";
    let mut s = line(t.cols.iter().map(|c| c.to_string()).collect());
    for r in &t.rows {
        s += &line(
            r.iter()
                .map(|v| match v {
                    Value::String(x) => x.clone(),
                    Value::Null => String::new(),
                    v => v.to_string(),
                })
                .collect(),
        );
    }
    s
}

async fn kinds(State(st): State<St>, h: HeaderMap) -> Response {
    let mut k: Vec<&str> = KINDS.to_vec();
    k.push(CREDITS);
    out(admin(&st, &h, |_| {
        Ok(json!({ "ok": true, "data": { "kinds": k } }))
    }))
}

async fn one(
    State(st): State<St>,
    h: HeaderMap,
    Path(kind): Path<String>,
    Query(w): Query<Win>,
) -> Response {
    let (name, as_csv) = match kind.strip_suffix(".csv") {
        Some(n) => (n.to_string(), true),
        None => (kind, false),
    };
    let (from, to) = window(st.0.now(), w.from, w.to);
    let t = admin(&st, &h, |_| st.0.report(&name, from, to).map_err(fail));
    match t {
        Ok(t) if as_csv => {
            let disp = format!("attachment; filename=\"report-{name}.csv\"");
            let head = [
                (header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()),
                (header::CONTENT_DISPOSITION, disp),
                (header::CACHE_CONTROL, "no-store".into()),
            ];
            (head, csv(&t)).into_response()
        }
        Ok(t) => out(Ok(json!({ "ok": true, "data": t }))),
        Err(e) => out(Err(e)),
    }
}
