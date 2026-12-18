//! W7-04a meta + status (CSRF; each change audited):
//! - PUT  /admin/api/pages/{id}/meta {slug?, title?} (`content.edit`) -> node;
//!   409 slug_taken, 422 bad_slug | bad_title | empty
//! - POST /admin/api/pages/{id}/status {to: draft|published|scheduled|archived, at_ms?}
//!   (`content.publish`) -> node; scheduled needs a future `at_ms` (422 bad_at);
//!   409 bad_transition. Archive hides the page from the site and never deletes.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_plugin_content::Status;
use serde::Deserialize;
use serde_json::json;

use super::{audit, gate, node, title_ok, tree_err, St};
use crate::state::{err, json};
use crate::wire::pages::{EDIT, PUBLISH};

const BAD: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Meta {
    slug: Option<String>,
    title: Option<String>,
}

pub(super) async fn meta(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<Meta>,
) -> Response {
    if let Err(r) = gate(&st, s.user, EDIT) {
        return *r;
    }
    if b.slug.is_none() && b.title.is_none() {
        return err(BAD, "empty");
    }
    if b.title.as_deref().is_some_and(|t| !title_ok(t)) {
        return err(BAD, "bad_title");
    }
    let mut n = match st.tree.get(&id) {
        Ok(n) => n,
        Err(e) => return tree_err(e),
    };
    if let Some(slug) = b.slug.as_deref().filter(|x| *x != n.slug) {
        n = match st.tree.rename(&id, slug) {
            Ok(n) => n,
            Err(e) => return tree_err(e),
        };
    }
    if let Some(t) = b.title.as_deref().map(str::trim).filter(|t| *t != n.title) {
        n = match st.tree.retitle(&id, t) {
            Ok(n) => n,
            Err(e) => return tree_err(e),
        };
    }
    let detail = json!({ "id": id, "slug": n.slug, "title": n.title });
    match audit(&st, s.user, "meta", &id, detail) {
        Ok(()) => json(StatusCode::OK, node(&n)),
        Err(r) => *r,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct To {
    to: String,
    at_ms: Option<i64>,
}

pub(super) async fn status(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<To>,
) -> Response {
    if let Err(r) = gate(&st, s.user, PUBLISH) {
        return *r;
    }
    let Ok(to) = b.to.parse::<Status>() else {
        return err(BAD, "bad_status");
    };
    let done = match (to, b.at_ms) {
        (Status::Scheduled, Some(at)) if at > crate::wire::now_ms() => st.tree.schedule(&id, at),
        (Status::Scheduled, _) => return err(BAD, "bad_at"),
        (_, Some(_)) => return err(BAD, "bad_at"),
        (Status::Draft, None) => st.tree.to_draft(&id),
        (Status::Published, None) => st.tree.publish(&id),
        (Status::Archived, None) => st.tree.archive(&id),
    };
    let n = match done {
        Ok(n) => n,
        Err(e) => return tree_err(e),
    };
    let detail = json!({ "id": id, "status": n.status.as_str(), "at_ms": n.publish_at });
    match audit(&st, s.user, "status", &id, detail) {
        Ok(()) => json(StatusCode::OK, node(&n)),
        Err(r) => *r,
    }
}
