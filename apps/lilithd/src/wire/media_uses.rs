//! OH-32 media uses from content: after every successful admin pages write (status,
//! blocks, restore, cover, meta) the media library learns which items each content node
//! names (cover setting + any `/p/media/<id>/..` or `media:<id>` string in its latest
//! blocks) and whether that node is visible (published, all ancestors published). The
//! public `/p/media` route serves only items a visible owner uses, so a published cover
//! answers 200, a draft-only one 404, and unpublishing takes it dark again (rows kept,
//! `published = 0`; nothing is deleted). Owners are `content:node:<id>` (ids survive
//! renames). The pass is whole-tree and idempotent: small sites, and it can never drift.
//! Media compiled out = the router passes through untouched; media off = no pass.
//! Not covered here: the scheduled-publish sweep and MCP `pages.set_status` (the next
//! admin write resyncs; [`sync`] is public for those hooks).

use axum::Router;

/// Owner prefix for content nodes in `media_uses`.
pub const OWNER: &str = "content:node:";

/// `r` with the resync layer (media compiled in), or `r` as is.
#[cfg(feature = "media")]
pub fn wrap(b: &crate::Booted, r: Router) -> Router {
    use axum::extract::Request;
    use axum::http::Method;
    use axum::middleware::{from_fn, Next};
    let lib = match crate::wire::media::library(&b.state.store, &b.loaded) {
        Ok(l) => l,
        Err(e) => {
            tracing::error!(error = %e, "media uses: no library; pages writes won't resync");
            return r;
        }
    };
    let app = b.state.clone();
    r.layer(from_fn(move |req: Request, next: Next| {
        let (lib, app) = (lib.clone(), app.clone());
        async move {
            let write = req.method() != Method::GET;
            let res = next.run(req).await;
            let on = app.plugins.is_enabled("media").unwrap_or(false);
            if write && on && res.status().is_success() {
                if let Err(e) = sync(&app.store, &lib) {
                    tracing::warn!(error = %e, "media uses: resync failed");
                }
            }
            res
        }
    }))
}

/// Without media: nothing to record.
#[cfg(not(feature = "media"))]
pub fn wrap(_: &crate::Booted, r: Router) -> Router {
    r
}

#[cfg(feature = "media")]
pub use imp::sync;

#[cfg(feature = "media")]
mod imp {
    use std::collections::HashSet;

    use lilith_plugin_content::discover::visible;
    use lilith_plugin_media::{id_of, Library};
    use lilith_store::Store;
    use serde_json::Value;

    use super::OWNER;

    /// Each node: id, latest blocks body, own cover setting.
    const NODES: &str = "SELECT n.id, \
        COALESCE((SELECT body FROM content_revisions r WHERE r.node_id = n.id \
                  ORDER BY r.rev DESC LIMIT 1), '[]'), \
        COALESCE((SELECT value FROM content_settings s \
                  WHERE s.node_id = n.id AND s.key = 'cover'), '') \
        FROM content_nodes n ORDER BY n.id";
    const KNOWN: &str = "SELECT DISTINCT owner FROM media_uses WHERE owner LIKE 'content:node:%'";

    /// Record every content node's media uses; the number of owners written.
    pub fn sync(store: &Store, lib: &Library) -> Result<usize, String> {
        let (nodes, live, known) = store
            .read(|c| {
                let nodes: Vec<(String, String, String)> = c.all(NODES, [])?;
                let live = visible(c).map_err(|e| lilith_store::Error::Refused(e.to_string()))?;
                let known: Vec<(String,)> = c.all(KNOWN, [])?;
                Ok((nodes, live, known))
            })
            .map_err(|e| e.to_string())?;
        let live: HashSet<String> = live.into_iter().map(|e| e.id).collect();
        let known: HashSet<String> = known.into_iter().map(|(o,)| o).collect();
        let mut wrote = 0;
        for (id, body, cover) in nodes {
            let mut ids = Vec::new();
            for text in [body.as_str(), cover.as_str()] {
                if let Ok(v) = serde_json::from_str::<Value>(text) {
                    collect(&v, &mut ids);
                }
            }
            let owner = format!("{OWNER}{id}");
            if ids.is_empty() && !known.contains(&owner) {
                continue;
            }
            lib.set_uses(&owner, &ids, live.contains(&id))
                .map_err(|e| e.to_string())?;
            wrote += 1;
        }
        Ok(wrote)
    }

    /// Every library item id named by a string anywhere in `v` (deduplicated, in order).
    fn collect(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) => {
                if let Some(id) = id_of(s).filter(|id| !out.iter().any(|o| o == id)) {
                    out.push(id.to_string());
                }
            }
            Value::Array(a) => a.iter().for_each(|x| collect(x, out)),
            Value::Object(m) => m.values().for_each(|x| collect(x, out)),
            _ => {}
        }
    }
}
