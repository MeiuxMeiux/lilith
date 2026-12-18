//! DS-49 idea -> roadmap (staff, `tickets.triage`, CSRF; audited `ticket.roadmap`):
//! - POST /admin/api/tickets/{id}/roadmap -> {item, status, public, votes, created}
//!   files the idea once as a private roadmap request (origin `tickets:<id>`); a second
//!   call returns the same item. 409 not_idea for bug/question, 404 roadmap_off when the
//!   roadmap plugin is off or not built.
//! - [`linked`]: the ticket detail's `roadmap` field (the link + live votes, or null).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_plugin_tickets::web::refuse;
use serde_json::{json as j, Value};

use super::{audited, gate, St, TRIAGE};
use crate::state::err;

fn origin(id: &str) -> String {
    format!("tickets:{id}")
}

#[cfg(feature = "roadmap")]
fn board(st: &St) -> Option<lilith_plugin_roadmap::Board> {
    if !st.app.plugins.is_enabled("roadmap").unwrap_or(false) {
        return None;
    }
    let store = &st.app.store;
    let walled = lilith_store::PluginStore::new(store.clone(), crate::wire::roadmap::PREFIX);
    let member = crate::wire::roadmap::is_member(store.clone());
    let clock = std::sync::Arc::new(crate::wire::now_ms);
    walled
        .ok()
        .map(|h| lilith_plugin_roadmap::Board::new(h, clock, member))
}

#[cfg(feature = "roadmap")]
fn shown(l: &lilith_plugin_roadmap::Linked) -> Value {
    j!({ "item": l.item, "status": l.status, "public": l.public, "votes": l.votes,
         "created": l.created })
}

/// The ticket's roadmap link with live votes, or null (roadmap off or never filed).
pub(super) fn linked(st: &St, id: &str) -> Value {
    #[cfg(feature = "roadmap")]
    if let Some(Ok(Some(l))) = board(st).map(|b| b.linked(&origin(id))) {
        return shown(&l);
    }
    let _ = (st, origin(id));
    Value::Null
}

pub(super) async fn roadmap(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = gate(&st, s.user, TRIAGE) {
        return *r;
    }
    let t = match st.book.get(&id) {
        Ok(t) => t,
        Err(e) => return refuse(&e),
    };
    if t.kind.as_str() != "idea" {
        return err(StatusCode::CONFLICT, "not_idea");
    }
    #[cfg(feature = "roadmap")]
    if let Some(b) = board(&st) {
        let user = s.user.to_string();
        return match b.request_from(&origin(&id), &t.title, &t.body, &user) {
            Ok(l) => {
                let detail = j!({ "id": id, "item": l.item, "created": l.created });
                audited(&st, s.user, "roadmap", &id, detail, shown(&l))
            }
            Err(e) => crate::state::internal(e),
        };
    }
    let _ = audited;
    err(StatusCode::NOT_FOUND, "roadmap_off")
}
