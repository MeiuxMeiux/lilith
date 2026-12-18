//! W7-05b staff writes (CSRF; each audited as `ticket.<what>` `{detail}`):
//! - POST /admin/api/tickets/{id}/status {to} (`tickets.triage`; 409 bad_transition)
//! - POST /admin/api/tickets/{id}/comments {body, internal} (`tickets.view`)
//! - POST /admin/api/tickets/{id}/hide (`tickets.triage`): wontfix + hidden, never deletes

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_plugin_tickets::web::refuse;
use lilith_plugin_tickets::{Status, Ticket};
use serde::Deserialize;
use serde_json::{json as j, Value};

use super::{audited, gate, view, St, TRIAGE, VIEW};
use crate::state::err;

const BAD: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct To {
    to: String,
}

pub(super) async fn status(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<To>,
) -> Response {
    if let Err(r) = gate(&st, s.user, TRIAGE) {
        return *r;
    }
    let Some(to) = Status::parse(&b.to) else {
        return err(BAD, "bad_status");
    };
    let from = st.book.get(&id).map(|t| t.status.as_str());
    match st.book.set_status(&id, to, &s.user.to_string()) {
        Ok(t) => {
            let detail = j!({ "id": id, "from": from.unwrap_or(""), "to": to.as_str() });
            audited(&st, s.user, "status", &id, detail, brief(&t))
        }
        Err(e) => refuse(&e),
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Note {
    body: String,
    #[serde(default)]
    internal: bool,
}

pub(super) async fn comment(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<Note>,
) -> Response {
    if let Err(r) = gate(&st, s.user, VIEW) {
        return *r;
    }
    match st
        .book
        .comment(&id, &s.user.to_string(), &b.body, b.internal)
    {
        Ok(c) => {
            let detail = j!({ "id": id, "comment": c.id, "internal": c.internal });
            audited(&st, s.user, "comment", &id, detail, view::comment(&c))
        }
        Err(e) => refuse(&e),
    }
}

pub(super) async fn hide(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = gate(&st, s.user, TRIAGE) {
        return *r;
    }
    match st.book.hide(&id, &s.user.to_string()) {
        Ok(t) => audited(&st, s.user, "hide", &id, j!({ "id": id }), brief(&t)),
        Err(e) => refuse(&e),
    }
}

/// `{id, number, status, hidden}` after a move.
fn brief(t: &Ticket) -> Value {
    j!({ "id": t.id, "number": t.number, "status": t.status.as_str(), "hidden": t.hidden })
}
