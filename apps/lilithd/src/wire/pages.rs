//! W7-04a pages admin API over the content plugin (Tree + Revisions). Signed in, perms
//! checked live per request: GET = `content.edit` (drafts are not public; members hold
//! `content.view` for the site only), writes = `content.edit`, status = `content.publish`.
//! CSRF on writes; every write is an audit row `{detail: {id, rev|status|slug|title}}`.
//! Content disabled = 404 `content_off`. No delete: archive is a status; revisions are
//! append-only and restore appends a new one. Publish goes through the Tree (IndexNow +
//! the site's (updated, rev) eviction). Preview renders via `site::preview` (no cache).
//! Code: `pages_kit` (router, gate, JSON), `pages_view`, `pages_write`, `pages_blocks`.

#[cfg(feature = "content")]
#[path = "pages_kit.rs"]
mod kit;
#[cfg(feature = "content")]
pub use kit::SiteRef;
#[cfg(feature = "content")]
#[path = "media_uses.rs"]
pub mod media_uses; // OH-32
#[cfg(feature = "content")]
#[path = "search_live.rs"]
mod search_live; // OH-35

/// The pages routes; each successful write resyncs media uses (OH-32) and search (OH-35).
#[cfg(feature = "content")]
pub fn routes(b: &crate::Booted, site: SiteRef) -> axum::Router {
    search_live::wrap(b, media_uses::wrap(b, kit::routes(b, site)))
}

pub const VIEW: &str = "content.edit";
pub const EDIT: &str = "content.edit";
pub const PUBLISH: &str = "content.publish";
/// Request body cap for PUT blocks, and the block count cap.
pub const MAX_BYTES: usize = 256 * 1024;
pub const MAX_BLOCKS: usize = 200;

/// Without the content plugin there is no site to preview through.
#[cfg(not(feature = "content"))]
pub type SiteRef = Option<()>;

/// Without the content plugin: no routes.
#[cfg(not(feature = "content"))]
pub fn routes(_: &crate::Booted, _: SiteRef) -> axum::Router {
    axum::Router::new()
}
