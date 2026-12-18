//! Portable folder import/export (card C6-09): content as files agents can author.
//!
//! [`Portable::export`] writes a NEW folder (refuses an existing one) with one
//! `<slug>.json` per node (front matter + canonical JSON blocks) and a `<slug>.md`
//! rendering for humans; children live in `<slug>/`. Media are refs only (the image
//! keys the blocks name): no bucket listing, no bytes.
//!
//! [`Portable::import`] merges, never replaces: new nodes are added, identical ones
//! skipped, and a node whose id or path exists with different content is reported as
//! a [`Conflict`] and left untouched. Every body goes through [`sanitize::clean`] (the
//! editor's block model: unknown -> placeholder, embed allowlist, depth cap), and the
//! folder walk refuses `..`, symlinks, non-slug names and oversize files.

mod doc;
mod export;
pub mod fixture;
mod import;
mod load;
mod md;
mod merge;
pub mod sanitize;
mod seed;
mod update;
mod walk;

use std::fmt;
use std::path::PathBuf;

use lilith_store::Store;

use crate::blocks::RenderCfg;
use crate::tree::Clock;

pub use doc::{hash, Doc};
pub use md::markdown;
pub use seed::seed_site;
pub use update::{Held, Hold, Updated, IMPORT_AUTHOR};

/// Largest node file read (bytes).
pub const MAX_FILE: u64 = 2 << 20;
/// Largest total of node files read per import (bytes).
pub const MAX_TOTAL: u64 = 64 << 20;
/// Most node files per import.
pub const MAX_FILES: usize = 10_000;
/// Deepest folder nesting walked.
pub const MAX_DIRS: usize = 32;

/// Hard failures; per-file problems are reported in [`Report::refused`] instead.
#[derive(Debug, thiserror::Error)]
pub enum PortError {
    #[error("content store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("{0} already exists; export only writes a new folder")]
    Exists(PathBuf),
    #[error("{0} is not a plain folder")]
    NotAFolder(PathBuf),
    #[error("import over its cap: {0}")]
    TooLarge(&'static str),
    #[error("stored content unreadable: {0}")]
    Corrupt(String),
}

/// Why an incoming node was not added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Same id and path, different content.
    Changed,
    /// The id exists at another path.
    IdElsewhere,
    /// The path is held by a node with another id.
    PathTaken,
}

/// An incoming node that collides with an existing one (which is left as is).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    pub path: String,
    pub reason: Reason,
    /// sha256 of the existing node's canonical document.
    pub existing: String,
    /// sha256 of the incoming (sanitized) document.
    pub incoming: String,
}

/// A file or entry that was refused (and ignored).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    pub path: String,
    pub reason: String,
}

/// What an import did. Paths are slug paths like `journal/moon-notes`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub added: Vec<String>,
    pub skipped: Vec<String>,
    pub conflicts: Vec<Conflict>,
    pub refused: Vec<Refused>,
}

/// Import/export over the content tables. Cheap to clone.
#[derive(Clone)]
pub struct Portable {
    store: Store,
    clock: Clock,
    cfg: RenderCfg,
}

impl fmt::Debug for Portable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Portable").finish_non_exhaustive()
    }
}

impl Portable {
    /// Over a store that ran the plugin's migrations; `cfg` is the editor's embed allowlist.
    pub fn new(store: Store, clock: Clock, cfg: RenderCfg) -> Self {
        Self { store, clock, cfg }
    }
}

/// True for a valid slug (same rule as the tree: 1-96 letters, digits, '-' or '_').
pub(crate) fn is_slug(s: &str) -> bool {
    (1..=96).contains(&s.chars().count())
        && s.chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}
