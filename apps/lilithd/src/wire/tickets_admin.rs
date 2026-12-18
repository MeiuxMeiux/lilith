//! W7-05b staff API over the tickets book. Signed in, perms read live per request:
//! reads and comments = `tickets.view`, status and hide = `tickets.triage`. CSRF on
//! writes; each write is a kernel audit event `ticket.<what>` `{detail}`. Tickets
//! disabled = 404 `tickets_off`. No delete: hide is wontfix + hidden.
//! - GET  /admin/api/tickets?status=&kind=&q= -> [{id, number, title, kind, status,
//!   created, comments, shots}]
//! - GET  /admin/api/tickets/{id}, GET .../shots/{shot} ([`view`])
//! - POST /admin/api/tickets/{id}/status {to} (409 bad_transition)
//! - POST /admin/api/tickets/{id}/comments {body, internal}
//! - POST /admin/api/tickets/{id}/hide
//! - POST /admin/api/tickets/{id}/roadmap (idea -> roadmap request, [`idea`])

use axum::extract::State;
use axum::http::StatusCode;
use axum::http::Uri;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Router;
use lilith_auth::session::http::RequireSession;
use lilith_plugin_tickets::web::{json, refuse, Objects};
use lilith_plugin_tickets::{Book, Filter, Kind, Status, Summary};
use lilith_store::Ulid;
use serde_json::{json as j, Value};

use crate::audit::append_on;
use crate::perms::role_with;
use crate::state::{err, internal, AppState};

#[path = "tickets_idea.rs"]
mod idea;
#[path = "tickets_view.rs"]
mod view;
#[path = "tickets_write.rs"]
mod write;

pub const VIEW: &str = "tickets.view";
pub const TRIAGE: &str = "tickets.triage";
const BAD: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

#[derive(Clone)]
struct St {
    app: AppState,
    book: Book,
    objects: Objects,
}

/// The staff routes (merged under the session layer); wiring failure = no routes.
pub fn routes(b: &crate::Booted) -> Router {
    // Staff routes never create a ticket, so the origin (page_url guard) is not used here.
    let origin = super::origin(&b.loaded, "localhost");
    let (book, objects) = match super::parts(&b.state.store, &b.loaded, &origin) {
        Ok(p) => p,
        Err(e) => {
            tracing::error!(error = %e, "tickets admin off");
            return Router::new();
        }
    };
    let st = St {
        app: b.state.clone(),
        book,
        objects,
    };
    let one = "/admin/api/tickets/{id}";
    Router::new()
        .route("/admin/api/tickets", get(list))
        .route(one, get(view::one))
        .route(&format!("{one}/shots/{{shot}}"), get(view::shot))
        .route(&format!("{one}/status"), post(write::status))
        .route(&format!("{one}/comments"), post(write::comment))
        .route(&format!("{one}/hide"), post(write::hide))
        .route(&format!("{one}/roadmap"), post(idea::roadmap))
        .with_state(st)
}

/// `Ok` when tickets is on and `user` holds `perm` right now; else the response to send.
fn gate(st: &St, user: Ulid, perm: &str) -> Result<(), Box<Response>> {
    if !st.app.plugins.is_enabled(super::ID).unwrap_or(false) {
        return Err(Box::new(err(StatusCode::NOT_FOUND, "tickets_off")));
    }
    role_with(&st.app, user, perm).map(|_| ())
}

/// Append `ticket.<what>` for `id` with `{detail}`, then answer `ok`.
fn audited(st: &St, user: Ulid, what: &str, id: &str, detail: Value, ok: Value) -> Response {
    let (u, action) = (user.to_string(), format!("ticket.{what}"));
    let data = j!({ "detail": detail }).to_string();
    match st.app.store.write(|c| append_on(c, &u, &action, id, &data)) {
        Ok(_) => json(StatusCode::OK, ok),
        Err(e) => internal(e),
    }
}

/// One query parameter (form-decoded), empty = absent.
fn param(uri: &Uri, key: &str) -> Option<String> {
    let q = uri.query().unwrap_or("").as_bytes();
    let mut it = url::form_urlencoded::parse(q).filter(|(k, v)| k == key && !v.is_empty());
    it.next().map(|(_, v)| v.into_owned())
}

async fn list(State(st): State<St>, RequireSession(s): RequireSession, uri: Uri) -> Response {
    if let Err(r) = gate(&st, s.user, VIEW) {
        return *r;
    }
    let status = match param(&uri, "status").map(|x| Status::parse(&x)) {
        Some(None) => return err(BAD, "bad_status"),
        s => s.flatten(),
    };
    let kind = match param(&uri, "kind").map(|x| Kind::parse(&x)) {
        Some(None) => return err(BAD, "bad_kind"),
        k => k.flatten(),
    };
    let q = param(&uri, "q");
    let f = Filter {
        status,
        kind,
        q,
        include_hidden: false,
    };
    match st.book.summaries(&f) {
        Ok(rows) => json(StatusCode::OK, j!(rows.iter().map(row).collect::<Vec<_>>())),
        Err(e) => refuse(&e),
    }
}

/// One list row as the panel reads it.
fn row(r: &Summary) -> Value {
    j!({
        "id": r.id, "number": r.number, "title": r.title, "kind": r.kind.as_str(),
        "status": r.status.as_str(), "created": r.created, "comments": r.comments, "shots": r.shots,
    })
}
