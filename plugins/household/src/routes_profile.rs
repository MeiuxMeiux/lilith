//! Staff profile routes (DD-37 contract, ui/admin/household/src/profile_api.js), all under
//! `/api/admin/profiles/{guardian|kid}/{id}` and `household.view`. Notes, tags, files,
//! timeline and viewers are staff-only: no guardian route reads them. Every view or change
//! is in the access log (the `viewers` list shows it back).

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post, put};
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};

use crate::model::Error;
use crate::notes::Note;
use crate::routes::{fail, gate, out, St, R, VIEW};
use crate::routes_admin::stamp;
use crate::timeline::Subject;

pub(crate) const P: &str = "/api/admin/profiles/{kind}/{id}";

pub(crate) fn router() -> Router<St> {
    Router::new()
        .route(P, get(profile))
        .route(&format!("{P}/notes"), post(add_note))
        .route(&format!("{P}/notes/{{nid}}"), put(pin_note))
        .route(&format!("{P}/tags"), put(set_tags))
}

/// Profile routes map a kid photo without consent to 409 (the panel's word).
pub(crate) fn pfail(e: Error) -> (StatusCode, &'static str) {
    match e {
        Error::ConsentRequired => (StatusCode::CONFLICT, e.word()),
        e => fail(e),
    }
}

/// The staff member and the parsed subject.
pub(crate) fn subject(st: &St, head: &HeaderMap, kind: &str, id: &str) -> R<(String, Subject)> {
    let who = gate(st, head, VIEW)?;
    Ok((who, Subject::parse(kind, id).map_err(fail)?))
}

fn note(n: Note) -> Value {
    json!({ "id": n.id, "body": n.body, "author": n.author, "at": stamp(n.at), "pinned": n.pinned })
}

async fn profile(
    State(st): State<St>,
    head: HeaderMap,
    Path((k, id)): Path<(String, String)>,
) -> Response {
    out((|| {
        let (who, s) = subject(&st, &head, &k, &id)?;
        let h = &st.0;
        let kid = h.view(&who, &s).map_err(fail)?;
        let name = |m: &str| st.1.name(m).unwrap_or_else(|| m.to_string());
        let (title, guardian, consent) = match kid {
            Some((n, g, c)) => (n, json!({ "id": g, "name": name(&g) }), c),
            None => (name(&s.id), Value::Null, false),
        };
        let notes: Vec<Value> = h.notes(&s).map_err(fail)?.into_iter().map(note).collect();
        let files: Vec<Value> = (h.files(&s).map_err(fail)?.into_iter())
            .map(|f| {
                json!({ "id": f.id, "name": f.name, "kind": f.kind, "size": f.size,
                             "at": stamp(f.at), "by": name(&f.by) })
            })
            .collect();
        let timeline: Vec<Value> = (h.timeline(&s, 200).map_err(fail)?.into_iter())
            .map(
                |e| json!({ "type": e.kind, "text": e.text, "by": name(&e.by), "at": stamp(e.at) }),
            )
            .collect();
        let viewers: Vec<Value> = (h.access_log(&s.id, 200).map_err(fail)?.into_iter())
            .map(|r| json!({ "who": name(&r.actor), "action": r.action, "change": r.kind == "change",
                             "what": r.reason.chars().take(60).collect::<String>(), "at": stamp(r.at) }))
            .collect();
        Ok(
            json!({ "id": s.id, "kind": s.word(), "name": title, "guardian": guardian,
                   "consent_photo": consent, "tags": h.tags(&s).map_err(fail)?,
                   "tag_options": h.tag_options().map_err(fail)?, "notes": notes,
                   "files": files, "timeline": timeline, "viewers": viewers }),
        )
    })())
}

#[derive(Deserialize)]
struct NewNote {
    #[serde(default)]
    body: String,
    #[serde(default)]
    pinned: bool,
}

async fn add_note(
    State(st): State<St>,
    head: HeaderMap,
    Path((k, id)): Path<(String, String)>,
    Json(b): Json<NewNote>,
) -> Response {
    out((|| {
        let (who, s) = subject(&st, &head, &k, &id)?;
        Ok(note(
            st.0.add_note(&who, &s, &b.body, b.pinned).map_err(fail)?,
        ))
    })())
}

#[derive(Deserialize)]
struct Pin {
    pinned: bool,
}

async fn pin_note(
    State(st): State<St>,
    head: HeaderMap,
    Path((k, id, nid)): Path<(String, String, String)>,
    Json(b): Json<Pin>,
) -> Response {
    out((|| {
        let (who, s) = subject(&st, &head, &k, &id)?;
        Ok(note(st.0.pin_note(&who, &s, &nid, b.pinned).map_err(fail)?))
    })())
}

#[derive(Deserialize)]
struct Tags {
    #[serde(default)]
    tags: Vec<String>,
}

async fn set_tags(
    State(st): State<St>,
    head: HeaderMap,
    Path((k, id)): Path<(String, String)>,
    Json(b): Json<Tags>,
) -> Response {
    out((|| {
        let (who, s) = subject(&st, &head, &k, &id)?;
        Ok(json!({ "tags": st.0.set_tags(&who, &s, &b.tags).map_err(fail)? }))
    })())
}
