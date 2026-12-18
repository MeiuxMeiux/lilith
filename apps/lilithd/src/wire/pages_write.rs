//! W7-04a writes (CSRF, `content.edit`, each one audited; meta + status: pages_status):
//! - POST /admin/api/pages {parent, slug, title, kind?} -> 201 node (draft); kind "page"
//!   (default) | "post" (OH-42), else 422 bad_kind; 409 slug_taken
//! - PUT  /admin/api/pages/{id}/blocks {base_rev, blocks} -> {rev}; stale = 409
//!   {error: "stale", current}; bad block = 422 (pages_blocks); > 200 blocks = 422
//!   `too_many_blocks`; body > 256 KB = 413 `too_large`
//! - POST /admin/api/pages/{id}/restore {rev} -> {rev, restored_from}

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::Json;
use lilith_auth::session::http::{CsrfGuard, RequireSession};
use lilith_plugin_content::{Kind, RenderCfg};
use serde::Deserialize;
use serde_json::{json, Value};

use super::{audit, blocks::first_bad, gate, node, respond_rev, title_ok, tree_err, St};
use crate::state::{err, internal, json};
use crate::wire::pages::{EDIT, MAX_BLOCKS, MAX_BYTES};

const BAD: StatusCode = StatusCode::UNPROCESSABLE_ENTITY;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct New {
    #[serde(default)]
    parent: String,
    slug: String,
    title: String,
    #[serde(default)]
    kind: Option<String>,
}

pub(super) async fn create(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Json(b): Json<New>,
) -> Response {
    if let Err(r) = gate(&st, s.user, EDIT) {
        return *r;
    }
    if !title_ok(&b.title) {
        return err(BAD, "bad_title");
    }
    let kind = match b.kind.as_deref() {
        None | Some("page") => Kind::Page,
        Some("post") => Kind::Post,
        Some(_) => return err(BAD, "bad_kind"),
    };
    let parent = (!b.parent.is_empty()).then_some(b.parent.as_str());
    let n = match st.tree.create(parent, kind, &b.slug, b.title.trim()) {
        Ok(n) => n,
        Err(e) => return tree_err(e),
    };
    let detail = json!({ "id": n.id, "slug": n.slug, "parent": b.parent, "kind": kind.as_str() });
    match audit(&st, s.user, "create", &n.id, detail) {
        Ok(()) => json(StatusCode::CREATED, node(&n)),
        Err(r) => *r,
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Blocks {
    base_rev: i64,
    blocks: Vec<Value>,
}

pub(super) async fn blocks(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    raw: Bytes,
) -> Response {
    if let Err(r) = gate(&st, s.user, EDIT) {
        return *r;
    }
    if raw.len() > MAX_BYTES {
        return err(StatusCode::PAYLOAD_TOO_LARGE, "too_large");
    }
    let Ok(b) = serde_json::from_slice::<Blocks>(&raw) else {
        return err(BAD, "bad_body");
    };
    if b.blocks.len() > MAX_BLOCKS {
        return err(BAD, "too_many_blocks");
    }
    if let Some((index, reason)) = first_bad(&b.blocks, &RenderCfg::default()) {
        return json(
            BAD,
            json!({"error": "bad_block", "index": index, "reason": reason}),
        );
    }
    let saved = {
        let Ok(_held) = st.save.lock() else {
            return internal("pages save lock poisoned");
        };
        let current = match st.revs.history(&id) {
            Ok(h) => h.last().map_or(0, |r| r.rev),
            Err(e) => return internal(e),
        };
        if current != b.base_rev {
            return json(
                StatusCode::CONFLICT,
                json!({ "error": "stale", "current": current }),
            );
        }
        st.revs.save(&id, &b.blocks, &s.user.to_string())
    };
    respond_rev(&st, s.user, "blocks", &id, saved)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Restore {
    rev: i64,
}

pub(super) async fn restore(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    _c: CsrfGuard,
    Path(id): Path<String>,
    Json(b): Json<Restore>,
) -> Response {
    if let Err(r) = gate(&st, s.user, EDIT) {
        return *r;
    }
    let saved = match st.save.lock() {
        Ok(_held) => st.revs.restore(&id, b.rev, &s.user.to_string()),
        Err(_) => return internal("pages save lock poisoned"),
    };
    respond_rev(&st, s.user, "restore", &id, saved)
}
