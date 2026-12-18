//! W7-05b staff reads (`tickets.view`):
//! - GET /admin/api/tickets/{id} -> {ticket: {..., page_url, user_agent, reporter (masked),
//!   hidden}, comments: [{author, body, internal, at}], shots: [{id, w, h}],
//!   anchor: {x_pct, y_pct, selector, viewport, skin} | null} (DS-49 the newest pin),
//!   roadmap: {item, status, public, votes} | null (DS-49 idea link)
//! - GET /admin/api/tickets/{id}/shots/{shot} -> the image bytes from media, content type
//!   from the attachment record, `no-store` + `nosniff`.

use axum::extract::{Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use lilith_auth::session::http::RequireSession;
use lilith_plugin_tickets::web::{json, refuse};
use lilith_plugin_tickets::{Comment, Reporter, Ticket};
use lilith_storage::ObjectKey;
use serde_json::{json as j, Value};

use super::{gate, St, VIEW};
use crate::state::{err, internal};

/// The reporter masked to kind and last four (`user:…1a2b`, `anon:…9f3c`).
pub(super) fn masked(r: &Reporter) -> String {
    let (kind, who) = match r {
        Reporter::User(u) => ("user", u),
        Reporter::Anon(h) => ("anon", h),
    };
    let tail: String = who
        .chars()
        .rev()
        .take(4)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    format!("{kind}:…{tail}")
}

/// One comment as the panel reads it.
pub(super) fn comment(c: &Comment) -> Value {
    j!({ "author": c.author, "body": c.body, "internal": c.internal, "at": c.created_at })
}

fn ticket(t: &Ticket) -> Value {
    j!({
        "id": t.id, "number": t.number, "title": t.title, "body": t.body,
        "kind": t.kind.as_str(), "status": t.status.as_str(), "hidden": t.hidden,
        "created": t.created_at, "updated": t.updated_at,
        "page_url": t.page_url.clone().unwrap_or_default(), "user_agent": t.user_agent,
        "reporter": masked(&t.reporter),
    })
}

pub(super) async fn one(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = gate(&st, s.user, VIEW) {
        return *r;
    }
    let got = st
        .book
        .get(&id)
        .and_then(|t| Ok((t, st.book.comments(&id)?, st.book.attachments(&id)?)))
        .and_then(|got| Ok((got, st.book.anchor(&id)?)));
    match got {
        Ok(((t, cs, shots), pin)) => json(
            StatusCode::OK,
            j!({
                "ticket": ticket(&t),
                "comments": cs.iter().map(comment).collect::<Vec<_>>(),
                "shots": shots.iter().map(|a| j!({ "id": a.id, "w": a.width, "h": a.height }))
                    .collect::<Vec<_>>(),
                "anchor": pin,
                "roadmap": super::idea::linked(&st, &id),
            }),
        ),
        Err(e) => refuse(&e),
    }
}

pub(super) async fn shot(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    Path((id, shot)): Path<(String, String)>,
) -> Response {
    if let Err(r) = gate(&st, s.user, VIEW) {
        return *r;
    }
    let a = match st.book.shot(&id, &shot) {
        Ok(a) => a,
        Err(e) => return refuse(&e),
    };
    // Only the three stored image types are ever served (the record is ours, but check).
    if !matches!(a.mime.as_str(), "image/png" | "image/jpeg" | "image/webp") {
        return err(StatusCode::NOT_FOUND, "not_found");
    }
    let key = match ObjectKey::parse(&a.media_key) {
        Ok(k) => k,
        Err(e) => return internal(e),
    };
    let bytes = match st.objects.get(&key) {
        Ok(b) => b,
        Err(e) => return internal(e),
    };
    let mut res = (StatusCode::OK, bytes).into_response();
    let h = res.headers_mut();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(match a.mime.as_str() {
            "image/png" => "image/png",
            "image/jpeg" => "image/jpeg",
            _ => "image/webp",
        }),
    );
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    res
}
