//! Admin routes under `/p/pricing/admin`, each behind the host: a live session (401),
//! then `pricing.edit` read live from RBAC (403); the PUT also needs the CSRF token (403).
//! - `GET /admin/book`: the live document in full (book, policy, expiries) + revision.
//! - `PUT /admin/book`: validate with lilith-pricing's strict decode; a bad document is
//!   422 with its typed `pricing.*` code and writes nothing. A good one appends the next
//!   revision and its audit event in one transaction (rows are never edited).
//! - `GET /admin/book/revisions`: revision history, newest first (metadata only).

use axum::body::to_bytes;
use axum::extract::{Request, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use serde_json::json;

use crate::books::PutError;
use crate::host::{Caller, EDIT_PERM};
use crate::public::{error, js, St};

/// Largest book document accepted.
pub const MAX_BOOK: usize = 256 * 1024;

/// The caller if signed in with `pricing.edit` (and a CSRF token when `csrf`).
fn gate(s: &St, req: &Request, csrf: bool) -> Result<Caller, StatusCode> {
    let Some(who) = s.host.who(req.headers()) else {
        return Err(StatusCode::UNAUTHORIZED);
    };
    if (csrf && !who.csrf_ok) || !s.host.can(&who.id, EDIT_PERM) {
        return Err(StatusCode::FORBIDDEN);
    }
    Ok(who)
}

async fn read(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = gate(&s, &req, false) {
        return r.into_response();
    }
    match s.books.live() {
        Ok(Some(l)) => js(
            StatusCode::OK,
            &json!({ "revision": l.version, "doc": l.doc }),
        ),
        Ok(None) => error(StatusCode::NOT_FOUND, "pricing.no_book"),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn put(State(s): State<St>, req: Request) -> Response {
    let who = match gate(&s, &req, true) {
        Ok(w) => w,
        Err(r) => return r.into_response(),
    };
    let Ok(body) = to_bytes(req.into_body(), MAX_BOOK).await else {
        return error(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    };
    let Ok(text) = std::str::from_utf8(&body) else {
        return error(
            StatusCode::UNPROCESSABLE_ENTITY,
            lilith_pricing::codes::DECODE,
        );
    };
    match s.books.put(text, &who.id, s.host.now_ms()) {
        Ok(rev) => js(StatusCode::OK, &json!({ "revision": rev })),
        Err(PutError::Invalid(e)) => js(
            StatusCode::UNPROCESSABLE_ENTITY,
            &json!({ "error": e.code, "detail": e.detail }),
        ),
        Err(PutError::Store(_)) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

async fn revisions(State(s): State<St>, req: Request) -> Response {
    if let Err(r) = gate(&s, &req, false) {
        return r.into_response();
    }
    match s.books.revisions() {
        Ok(list) => js(StatusCode::OK, &json!({ "revisions": list })),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

/// The admin book routes.
pub(crate) fn router(st: St) -> Router {
    Router::new()
        .route("/admin/book", get(read).put(put))
        .route("/admin/book/revisions", get(revisions))
        .with_state(st)
}
