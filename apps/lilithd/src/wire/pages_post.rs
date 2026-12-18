//! OH-07 post fields (`content.edit`; CSRF on writes; each save audited):
//! - GET /admin/api/pages/{id}/post -> {excerpt, cover: {media, src, alt} | null, tags}
//! - PUT /admin/api/pages/{id}/post {excerpt?, cover?: {media, alt} | null, tags?} -> same;
//!   422 bad_excerpt (> 200 chars) | bad_cover (no live library image, blank alt, media
//!   off) | bad_tag {tag} | too_many_tags (> 12) | empty.
//!
//! Excerpt = the node's own `summary` setting ("" clears it: the site derives one); cover =
//! own `cover` setting (the skin's Cover JSON plus `media`); tags = Discover tag/untag
//! (untag keeps the row inactive). Inherited settings are not this node's: read as empty.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::Response;
use axum::routing::get;
use axum::Router;
use lilith_auth::session::http::RequireSession;
use lilith_plugin_content::discover::{Base, Cfg, Discover};
use lilith_plugin_content::tree::system_clock;
use lilith_store::params;
use serde_json::{json, Value};

use super::{gate, tree_err, St};
use crate::state::{internal, json};
use crate::wire::pages::EDIT;

const TAGS: &str = "SELECT tag FROM content_tags WHERE node_id = ?1 AND active = 1 \
                    ORDER BY updated_at, tag_key";

#[derive(Clone)]
pub(super) struct P {
    pub(super) st: St,
    pub(super) disc: Option<Discover>,
    pub(super) media: media::Lib,
}

/// The post routes over the pages state (merged by pages_kit).
pub(super) fn routes(b: &crate::Booted, st: St) -> Router {
    let disc = Base::parse(&st.app.origin.to_ascii_lowercase())
        .ok()
        .map(|base| {
            Discover::new(
                st.app.store.clone(),
                system_clock(),
                Cfg::new(base, &st.app.product),
            )
        });
    let p = P {
        media: media::lib(b),
        st,
        disc,
    };
    Router::new()
        .route("/admin/api/pages/{id}/post", get(read).put(write::write))
        .with_state(p)
}

pub(super) fn own(p: &P, id: &str, key: &str) -> Result<Option<String>, Box<Response>> {
    match p.st.tree.setting(id, key) {
        Ok(r) => Ok(r.filter(|r| r.from == id).map(|r| r.value)),
        Err(e) => Err(Box::new(tree_err(e))),
    }
}

/// The post fields of `id` as the editor reads them.
pub(super) fn fields(p: &P, id: &str) -> Result<Value, Box<Response>> {
    let excerpt = own(p, id, "summary")?.unwrap_or_default();
    let cover = own(p, id, "cover")?
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .map(|c| json!({ "media": c["media"], "src": c["src"], "alt": c["alt"] }));
    let rows =
        p.st.app
            .store
            .read(|c| c.all::<(String,)>(TAGS, params![id]));
    let tags: Vec<String> = rows
        .map_err(|e| Box::new(internal(e)))?
        .into_iter()
        .map(|t| t.0)
        .collect();
    Ok(json!({ "excerpt": excerpt, "cover": cover, "tags": tags }))
}

async fn read(
    State(p): State<P>,
    RequireSession(s): RequireSession,
    Path(id): Path<String>,
) -> Response {
    if let Err(r) = gate(&p.st, s.user, EDIT) {
        return *r;
    }
    if let Err(e) = p.st.tree.get(&id) {
        return tree_err(e);
    }
    fields(&p, &id).map_or_else(|r| *r, |v| json(StatusCode::OK, v))
}

#[path = "pages_post_media.rs"]
mod media;
#[path = "pages_post_write.rs"]
mod write;
