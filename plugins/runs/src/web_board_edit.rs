//! Staff confirm through the checks gate ([`crate::Runs::confirm_checked`]: refused with
//! the unmet checks named, audited), the reasoned override ([`crate::Runs::override_checked`])
//! and the check list editor (never deletes; a new id comes from the label).

use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::json;

use crate::model::Error;
use crate::reqcheck::Check;
use crate::web::{fail, out, val, St};
use crate::web_admin::admin;
use crate::web_board_io as io;

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route("/api/admin/seats/{id}/confirm", post(confirm))
        .route("/api/admin/seats/{id}/override", post(over))
        .route("/api/admin/checks", get(list).put(edit))
}

/// A gate refusal names the unmet checks: `{ ok: false, error, unmet }`.
fn refused(e: Error) -> Response {
    let unmet = match &e {
        Error::Gate(n) => n.clone(),
        _ => vec![],
    };
    let (code, word) = fail(e);
    let body = json!({ "ok": false, "error": word, "unmet": unmet });
    (code, [(header::CACHE_CONTROL, "no-store")], Json(body)).into_response()
}

async fn confirm(State(st): State<St>, h: HeaderMap, Path(id): Path<String>) -> Response {
    match admin(&st, &h, |who| Ok(st.0.confirm_checked(&id, who))) {
        Ok(Ok(_)) => out(val(io::one(&st.0, &id))),
        Ok(Err(e)) => refused(e),
        Err(e) => out(Err(e)),
    }
}

#[derive(Deserialize)]
struct Why {
    reason: String,
}

async fn over(
    State(st): State<St>,
    h: HeaderMap,
    Path(id): Path<String>,
    Json(w): Json<Why>,
) -> Response {
    out(admin(&st, &h, |who| {
        val(st
            .0
            .override_checked(&id, who, &w.reason)
            .and_then(|_| io::one(&st.0, &id)))
    }))
}

async fn list(State(st): State<St>, h: HeaderMap) -> Response {
    out(admin(&st, &h, |_| {
        val(io::checks(&st.0, true).map(|c| json!({ "checks": c })))
    }))
}

#[derive(Deserialize)]
struct Def {
    id: Option<String>,
    label: String,
    #[serde(default)]
    required: bool,
    #[serde(default = "yes")]
    on: bool,
}
fn yes() -> bool {
    true
}
#[derive(Deserialize)]
struct Defs {
    checks: Vec<Def>,
}

async fn edit(State(st): State<St>, h: HeaderMap, Json(d): Json<Defs>) -> Response {
    out(admin(&st, &h, |who| {
        if d.checks.len() > 40
            || d.checks
                .iter()
                .any(|c| c.label.trim().is_empty() || c.label.len() > 120)
        {
            return Err((StatusCode::UNPROCESSABLE_ENTITY, "invalid"));
        }
        let mut taken: Vec<String> =
            st.0.checks()
                .map_err(fail)?
                .into_iter()
                .map(|c| c.id)
                .collect();
        for (i, c) in d.checks.iter().enumerate() {
            let id = c.id.clone().unwrap_or_else(|| io::slug(&c.label, &taken));
            let def = Check {
                id: id.clone(),
                label: c.label.clone(),
                required: c.required,
                active: c.on,
                sort: i as i64,
            };
            st.0.put_check(&def, who).map_err(fail)?;
            taken.push(id);
        }
        val(io::checks(&st.0, true).map(|c| json!({ "checks": c })))
    }))
}
