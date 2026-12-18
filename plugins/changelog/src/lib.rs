//! Changelog (card C6-07): release notes from conventional commits, release tags and
//! shipped card ids.
//!
//! - [`parse`] is a pure parser over `git log` text the CLI feeds (no git shell-out);
//!   [`conv`] turns conventional commits into drafts; [`release`] groups them by tag.
//! - [`Changelog::regenerate`] upserts releases and entries and never deletes
//!   (missing entries are marked superseded). Hand edits are overrides keyed by entry
//!   id and survive regeneration. Publishing a release freezes it.
//! - Outputs ([`render`]): CHANGELOG.md text, a public page (skin blocks, escaped by
//!   construction) and an in-app "what's new" JSON feed.
//!
//! Registration is compile-time only. Tables start with `changelog_`, migrations are
//! additive, routes mount under `/p/changelog`. Disabled means inert; nothing deletes.

pub mod conv;
pub mod export;
pub mod log;
pub mod parse;
pub mod release;
pub mod render;
pub mod routes;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use conv::{Draft, Kind};
pub use log::{Changelog, Clock, EntryView, Error, ReleaseView};
pub use parse::{Commit, LogError};

/// The plugin. `Default` has no changelog wired (manifest and contract checks only).
#[derive(Debug, Default, Clone)]
pub struct ChangelogPlugin {
    log: Option<Changelog>,
}

impl ChangelogPlugin {
    /// The plugin over the host's changelog; its public routes mount.
    pub fn new(log: Changelog) -> Self {
        Self { log: Some(log) }
    }
}

impl Plugin for ChangelogPlugin {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: include_str!("../migrations/0001_init.sql"),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "changelog ok" }));
        Some(match &self.log {
            Some(l) => r.merge(routes::router(l.clone())),
            None => r,
        })
    }
}
