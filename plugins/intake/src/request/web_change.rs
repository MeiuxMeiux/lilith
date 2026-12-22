//! Correction routes (BK-12), merged into the admin request router. Reads need
//! `intake.read` (or `intake.manage`); changes need `intake.manage` and CSRF, and write
//! their audit row in the change's own transaction.
//! - `GET /admin/requests/{id}/changes` every change that touched `id`, oldest first
//! - `POST /admin/requests/{id}/correct` `{note?, start_ms?, end_ms?, details?,
//!   override?, override_short?, undo_minutes?}` -> `{id}` (the new request; the old one is superseded)
//! - `POST /admin/requests/{id}/undo-change` `{}` -> `{id}` (the restored request)
//! - `GET /admin/requests/{id}/thread` the guest's texts (MSG-03), oldest first

use axum::extract::{Path, Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::request::Correction;
use crate::web::{failed, js, St};
use crate::web_gate::admin_body;

/// Undo window when the body names none (minutes).
pub const UNDO_MINUTES: i64 = 15;

async fn changes(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    if let Err(r) = super::reader(&s, &req) {
        return *r;
    }
    match s.intake.changes(&id) {
        Ok(rows) => js(StatusCode::OK, &json!({ "changes": rows })),
        Err(e) => failed(&e),
    }
}

async fn thread(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    if let Err(r) = super::reader(&s, &req) {
        return *r;
    }
    match s.intake.get_request(&id).and_then(|_| s.intake.thread(&id)) {
        Ok(rows) => js(StatusCode::OK, &json!({ "thread": rows })),
        Err(e) => failed(&e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fix {
    #[serde(default)]
    note: String,
    start_ms: Option<i64>,
    end_ms: Option<i64>,
    details: Option<Map<String, Value>>,
    #[serde(default, rename = "override")]
    override_ok: bool,
    #[serde(default)]
    override_short: bool,
    undo_minutes: Option<i64>,
}

fn audit<'a>(
    s: &'a St,
    actor: &'a str,
    name: &'a str,
    id: &'a str,
) -> impl Fn(&lilith_store::Conn<'_>, &str) -> lilith_store::Result<()> + 'a {
    move |c, to| {
        let data = json!({ "to": to }).to_string();
        (s.audit)(c, actor, name, id, &data)
    }
}

async fn correct(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    let (who, b) = match admin_body::<Fix>(&s, req, 32 * 1024).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let c = Correction {
        actor: &who.id,
        note: &b.note,
        start_ms: b.start_ms,
        end_ms: b.end_ms,
        details: b.details,
        override_ok: b.override_ok,
        override_short: b.override_short,
        undo_minutes: b.undo_minutes.unwrap_or(UNDO_MINUTES),
    };
    let after = audit(&s, &who.id, "intake.request.correct", &id);
    match s.intake.correct_with(&id, &c, &after) {
        Ok(to) => js(StatusCode::OK, &json!({ "id": to })),
        Err(e) => failed(&e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

async fn undo(State(s): State<St>, Path(id): Path<String>, req: Request) -> Response {
    let (who, Empty {}) = match admin_body::<Empty>(&s, req, 1024).await {
        Ok(v) => v,
        Err(r) => return *r,
    };
    let after = audit(&s, &who.id, "intake.request.undo_change", &id);
    match s.intake.undo_change_with(&id, &who.id, &after) {
        Ok(to) => js(StatusCode::OK, &json!({ "id": to })),
        Err(e) => failed(&e),
    }
}

pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/admin/requests/{id}/changes", get(changes))
        .route("/admin/requests/{id}/correct", post(correct))
        .route("/admin/requests/{id}/undo-change", post(undo))
        .route("/admin/requests/{id}/thread", get(thread))
        .with_state(st)
}
