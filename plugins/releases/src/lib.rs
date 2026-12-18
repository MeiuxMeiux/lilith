//! Releases (card BETA-REL-01): release manifests in the database, a beta-code gated
//! downloads page rendered from them, local storage by default, and an "installing an
//! unsigned app" help page.
//!
//! - [`model`] validates a release (channel, version, per-target size + sha256).
//! - [`Shelf`] publishes (a NEW frozen manifest), points a channel, rolls back (the
//!   manifest published before the current one) through an append-only pointer log,
//!   and mints and checks beta codes and download grants ([`codes`]), all hashed.
//! - [`LocalFiles`] keeps artifacts content-addressed; the manifest is the index, no
//!   folder is ever listed.
//! - [`routes`] mounts under `/p/releases`; `POST /unlock` is Anansi-guarded.
//!
//! Tables start with `releases_`, migrations are additive, disabled means inert;
//! nothing deletes.

pub mod codes;
pub mod files;
mod handle;
pub mod model;
pub mod page;
pub mod routes;
mod rows;
mod secret;
mod shelf;
mod stream;
mod strikes;

use std::sync::Arc;

use axum::routing::get;
use axum::Router;
use lilith_sdk::{MigrationSrc, Panel, Plugin};

pub use files::LocalFiles;
pub use handle::Shelf;
pub use model::{Artifact, NewRelease, Release};

/// Milliseconds since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

pub use strikes::{GRANTS_PER_HOUR, STRIKES, STRIKE_REFILL_MS, UNLOCKS_PER_MIN};
/// Downloads streamed at once (R2); beyond it `/dl` answers 503 + `Retry-After`.
pub const DL_SLOTS: usize = 3;

/// Shelf errors; nothing panics.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("releases store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("bad request: {0}")]
    Bad(&'static str),
    #[error("that version is already published on this channel")]
    Exists,
    #[error("no such release")]
    NoRelease,
    /// This hour's grant cap is spent (R6); retry after this many seconds.
    #[error("grant cap reached; retry in {0} s")]
    Saturated(u64),
}

pub type Result<T> = std::result::Result<T, Error>;

/// The plugin. `Default` has nothing wired (manifest and contract checks only).
#[derive(Default, Clone)]
pub struct Releases {
    shelf_opt: Option<Shelf>,
    files: Option<LocalFiles>,
}

impl std::fmt::Debug for Releases {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Releases").finish_non_exhaustive()
    }
}

impl Releases {
    /// The plugin over the host's shelf and local file store; its routes mount.
    pub fn new(shelf: Shelf, files: LocalFiles) -> Self {
        Self {
            shelf_opt: Some(shelf),
            files: Some(files),
        }
    }
}

impl Plugin for Releases {
    fn manifest(&self) -> &'static str {
        include_str!("../plugin.toml")
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        vec![MigrationSrc {
            version: 1,
            sql: include_str!("../migrations/0001_init.sql"),
        }]
    }
    /// `li-releases` (ui/admin/releases); the nav shows it only to releases.manage.
    fn panels(&self) -> Vec<Panel> {
        vec![Panel {
            id: "releases".into(),
            title: "Releases".into(),
        }]
    }
    fn routes(&self) -> Option<Router> {
        let r = Router::new().route("/ping", get(|| async { "releases ok" }));
        Some(match &self.shelf_opt {
            Some(s) => r.merge(routes::router(Wired {
                shelf: s.clone(),
                files: self.files.clone(),
                slots: Arc::new(tokio::sync::Semaphore::new(DL_SLOTS)),
            })),
            None => r,
        })
    }
}

/// Route state: a wired shelf, its file store, download slots.
#[derive(Clone)]
pub struct Wired {
    pub(crate) shelf: Shelf,
    pub(crate) files: Option<LocalFiles>,
    pub(crate) slots: Arc<tokio::sync::Semaphore>,
}

impl std::fmt::Debug for Wired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Wired")
            .field("files", &self.files.is_some())
            .finish_non_exhaustive()
    }
}
