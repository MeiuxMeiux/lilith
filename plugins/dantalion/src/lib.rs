//! Dantalion (LILITH-W7-01): a read-only archive of public forum posts and comments.
//!
//! - [`watch`]: the watch list (community, since, source, reason). Removing a watch
//!   pauses it; nothing deletes.
//! - [`source`]: adapters behind one [`Source`] trait, so a dead source does not kill
//!   the module: [`ArchiveSource`] (an archive HTTP API through a host [`Fetch`] port,
//!   which the host wires to lilith-egress) and [`FileSource`] (a dump file, offline).
//! - [`worker`]: one page per [`Worker::step`]; the cursor moves in the page's own
//!   transaction, so a kill at any point resumes where the last page landed. A polite
//!   per-source gap (kept across restarts) and backoff on failure.
//! - [`archive`]: the item store (authors hashed, upserts by id) and its FTS5 index;
//!   [`ItemSearch`] is the lilith-search kind.
//!
//! Tables start with `dantalion_`, migrations are additive, the handle is the host's
//! walled `PluginStore`. W7-02: [`label`] (cached, human outranks model), [`aggregate`], [`report`] dumps,
//! the routes of [`DantalionWeb`] (JSON + no-JS pages) and [`settings`].

pub mod aggregate;
pub mod archive;
mod browse;
mod cursor;
pub mod entity;
pub mod error;
mod html;
mod html_entity;
pub mod ingest;
pub mod item;
pub mod label;
mod lexicon;
pub mod mcp;
mod pace;
pub mod period;
mod reply;
pub mod report;
mod report_html;
mod row;
pub mod search;
pub mod settings;
pub mod source;
pub mod staging;
pub mod watch;
pub mod web;
mod web_agent;
mod web_browse;
mod web_entity;
mod web_write;
pub mod worker;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Plugin};

pub use archive::{Archive, Clock, ItemRow};
pub use browse::Community;
pub use entity::{Entities, Entity};
pub use error::{Error, Result};
pub use item::{author_hash, Kind, RawItem};
pub use label::{Label, Labeller, Lexicon};
pub use search::ItemSearch;
pub use settings::Settings;
pub use source::{ArchiveApi, ArchiveSource, Fetch, FileSource, PageReq, Source};
pub use staging::{Ingested, Staging, MAX_BACKLOG, MAX_PER_MINUTE};
pub use watch::{Watch, Watches};
pub use web::{Caller, DantalionWeb, Host};
pub use worker::{Pace, Sleep, Step, Worker};

/// The plugin id (also the table prefix stem).
pub const PLUGIN: &str = "dantalion";

/// The plugin. It carries no state: the worker and archive are built by the host.
#[derive(Debug, Default, Clone)]
pub struct DantalionPlugin;

impl Plugin for DantalionPlugin {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![
            MigrationSrc {
                version: 1,
                sql: include_str!("../migrations/0001_init.sql"),
            },
            MigrationSrc {
                version: 2,
                sql: include_str!("../migrations/0002_staging.sql"),
            },
            MigrationSrc {
                version: 3,
                sql: include_str!("../migrations/0003_labels.sql"),
            },
            MigrationSrc {
                version: 4,
                sql: include_str!("../migrations/0004_staging_by.sql"),
            },
        ]
    }
    fn settings_schema(&self) -> Option<&'static str> {
        Some(include_str!("../settings.schema.json"))
    }
    fn routes(&self) -> Option<Router> {
        Some(Router::new().route("/ping", get(|| async { "dantalion ok" })))
    }
}
