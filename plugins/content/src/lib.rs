//! Content: the first real lilith plugin (card C6-01). The node tree lives in
//! [`tree`]: area/page/section/post nodes with slugs, ordering, cycle-safe moves,
//! status (archive, never delete), scheduled publish via the `content.publish` job
//! and per-node settings inherited from the nearest ancestor. Card C6-02 adds typed
//! [`blocks`] (JSON, rendered through the skin) and append-only [`revisions`] with a
//! deterministic diff and restore-as-new. Card C6-06 adds [`discover`]: feeds,
//! FTS5 search, sitemap and tag pages over published content only. Card C6-09 adds [`portable`]:
//! folder export and merge-only import (conflicts reported, never overwritten).
//!
//! Registration is compile-time only: the host lists `Content::new(tree)` in its
//! plugins. Tables start with `content_`, migrations are additive, routes mount under
//! `/p/content`. Disabled means inert; disabling never deletes data.

pub mod blocks;
pub mod discover;
pub mod mcp;
mod mcp_hook;
mod mcp_read;
mod mcp_status;
mod mcp_write;
pub mod portable;
pub mod revisions;
pub mod revisions_diff;
mod revisions_rows;
pub mod site; // DS-06 chrome + identity settings
pub mod tree;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{JobHandler, McpTool, MigrationSrc, Plugin};

pub use blocks::{render, ContentBlock, RenderCfg};
pub use discover::Discover;
pub use portable::{Conflict, PortError, Portable, Reason, Refused, Report};
pub use revisions::{RevError, Revision, Revisions};
pub use revisions_diff::{diff, unified, Change};
pub use tree::{Clock, Error, Kind, Node, Resolved, Status, Tree, PUBLISH_JOB};

/// The plugin. `Default` has no tree wired (manifest and contract checks only); its
/// job then fails with a clear error instead of touching anything.
#[derive(Debug, Default, Clone)]
pub struct Content {
    tree: Option<Tree>,
    discover: Option<Discover>,
}

impl Content {
    /// The plugin over the host's tree (store + clock).
    pub fn new(tree: Tree) -> Self {
        Self {
            tree: Some(tree),
            discover: None,
        }
    }

    /// Wire discover: its routes mount and the publish job also syncs the search index.
    pub fn with_discover(mut self, d: Discover) -> Self {
        self.discover = Some(d);
        self
    }
}

impl Plugin for Content {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn settings_schema(&self) -> Option<&'static str> {
        Some(include_str!("../settings.schema.json")) // DS-05 embed providers
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![
            MigrationSrc {
                version: 1,
                sql: include_str!("../migrations/0001_init.sql"),
            },
            MigrationSrc {
                version: 2,
                sql: include_str!("../migrations/0002_revisions.sql"),
            },
            MigrationSrc {
                version: 3,
                sql: include_str!("../migrations/0003_discover.sql"),
            },
        ]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "content ok" }));
        Some(match &self.discover {
            Some(d) => r.merge(discover::router(d.clone())),
            None => r,
        })
    }
    /// W7-04d agent tools; handlers: [`mcp::tools`].
    fn mcp_tools(&self) -> Vec<McpTool> {
        mcp::descriptors()
    }
    fn jobs(&self) -> Vec<JobHandler> {
        let (tree, disc) = (self.tree.clone(), self.discover.clone());
        vec![JobHandler::new(PUBLISH_JOB, move |_payload| {
            let t = tree
                .as_ref()
                .ok_or("content: no tree wired into the plugin")?;
            t.publish_due().map_err(|e| e.to_string())?;
            match &disc {
                Some(d) => d.sync().map(|_| ()).map_err(|e| e.to_string()),
                None => Ok(()),
            }
        })]
    }
}
