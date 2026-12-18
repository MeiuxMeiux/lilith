//! W7-04a reads: list children, one page + latest revision, history, draft preview.
//! - GET /admin/api/pages?parent=<id|''> -> [{id, slug, title, status, children}]
//! - GET /admin/api/pages/{id} -> {node, rev, blocks} (rev 0, [] before the first save)
//! - GET /admin/api/pages/{id}/history -> {revs: [{rev, author, restored_from,
//!   created_at, blocks}]}, newest first
//! - GET /admin/api/pages/{id}/preview -> text/html of the latest revision through the
//!   site renderer (skin + season), no-store, frame-ancestors 'self', never site-cached.

use std::collections::HashMap;

use axum::extract::{Path, RawQuery, Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;
use lilith_auth::session::http::RequireSession;
use lilith_kernel::http::FrameAncestors;
use lilith_plugin_content::discover::body;
use lilith_plugin_content::Node;
use lilith_store::params;
use serde_json::{json, Value};

use super::{gate, node, tree_err, St};
use crate::state::{err, internal, json};
use crate::wire::pages::{EDIT, VIEW};

/// `?parent=<id>` (absent or empty = root), percent-decoded.
fn parent_of(q: Option<&str>) -> String {
    let pairs = form_urlencoded::parse(q.unwrap_or("").as_bytes());
    let mut found = pairs.filter(|(k, _)| k == "parent").map(|(_, v)| v);
    found.next().map(|v| v.into_owned()).unwrap_or_default()
}

pub(super) async fn list(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    RawQuery(q): RawQuery,
) -> Response {
    if let Err(r) = gate(&st, s.user, VIEW) {
        return *r;
    }
    let parent = parent_of(q.as_deref());
    let p = (!parent.is_empty()).then_some(parent.as_str());
    let nodes = match st.tree.children(p) {
        Ok(n) => n,
        Err(e) => return tree_err(e),
    };
    if let Some(Err(e)) = p.map(|id| st.tree.get(id)) {
        return tree_err(e);
    }
    let counts: Result<Vec<(String, i64)>, _> = st.app.store.read(|c| {
        c.all(
            "SELECT parent_id, count(*) FROM content_nodes WHERE parent_id IN
             (SELECT id FROM content_nodes WHERE parent_id = ?1) GROUP BY parent_id",
            params![parent],
        )
    });
    let counts: HashMap<String, i64> = match counts {
        Ok(c) => c.into_iter().collect(),
        Err(e) => return internal(e),
    };
    let row = |n: &Node| {
        let children = counts.get(&n.id).copied().unwrap_or(0);
        let status = n.status.as_str();
        json!({"id": n.id, "slug": n.slug, "title": n.title, "status": status, "children": children})
    };
    json(StatusCode::OK, nodes.iter().map(row).collect())
}

/// The node and its latest `(rev, blocks)`; `Err` = the response to send.
fn latest(st: &St, id: &str) -> Result<(Value, String, i64, Vec<Value>), Box<Response>> {
    let n = st.tree.get(id).map_err(|e| Box::new(tree_err(e)))?;
    let got = st.app.store.read(|c| Ok(body(c, id)));
    let (rev, blocks) = match got {
        Ok(Ok(b)) => b.unwrap_or((0, Vec::new())),
        Ok(Err(e)) => return Err(Box::new(internal(e))),
        Err(e) => return Err(Box::new(internal(e))),
    };
    Ok((node(&n), n.title, rev, blocks))
}

pub(super) async fn one(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = gate(&st, s.user, VIEW) {
        return *r;
    }
    match latest(&st, &id) {
        Ok((n, _, rev, blocks)) => json(
            StatusCode::OK,
            json!({ "node": n, "rev": rev, "blocks": blocks }),
        ),
        Err(r) => *r,
    }
}

pub(super) async fn history(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = gate(&st, s.user, VIEW) {
        return *r;
    }
    if let Err(e) = st.tree.get(&id) {
        return tree_err(e);
    }
    match st.revs.history(&id) {
        Ok(h) => {
            let revs: Vec<Value> = h
                .iter()
                .rev()
                .map(|r| {
                    json!({
                        "rev": r.rev, "author": r.author, "restored_from": r.restored_from,
                        "created_at": r.created_at, "blocks": r.blocks,
                    })
                })
                .collect();
            json(StatusCode::OK, json!({ "revs": revs }))
        }
        Err(e) => internal(e),
    }
}

pub(super) async fn preview(
    State(st): State<St>,
    RequireSession(s): RequireSession,
    Path(id): Path<String>,
    req: Request,
) -> Response {
    if let Err(r) = gate(&st, s.user, EDIT) {
        return *r;
    }
    let Some(site) = st.site.clone() else {
        return err(StatusCode::NOT_FOUND, "site_off");
    };
    let (_, title, _, blocks) = match latest(&st, &id) {
        Ok(l) => l,
        Err(r) => return *r,
    };
    let mut res = site.preview(&req, &title, &blocks);
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert("x-robots-tag", HeaderValue::from_static("noindex"));
    if let Some(f) = FrameAncestors::new(&["'self'"]) {
        res.extensions_mut().insert(f);
    }
    res
}
