//! The changelog over the host-built walled store handle (`changelog_` prefix,
//! SECURITY-REVIEW-1 P9). [`Changelog::regenerate`] upserts releases
//! and entries from a parsed log and never deletes (missing entries are marked
//! superseded); hand edits live in `changelog_overrides` keyed by entry id, which
//! regeneration never touches. Published releases are frozen.

mod edit;
mod regen;
pub use regen::Regen;
mod view;

use std::fmt;
use std::sync::Arc;

use lilith_store::{Conn, PluginStore};
pub use view::{EntryView, ReleaseView};

/// Milliseconds since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Changelog errors; nothing panics.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("changelog store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("log: {0}")]
    Log(#[from] crate::parse::LogError),
    #[error("entry {0} not found")]
    NoEntry(String),
    #[error("release {0} not found")]
    NoRelease(String),
    #[error("release {0} is published; it can no longer change")]
    Published(String),
    #[error("bad request: {0}")]
    Bad(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

/// The changelog handle. Cheap to clone.
#[derive(Clone)]
pub struct Changelog {
    store: PluginStore,
    clock: Clock,
}

impl fmt::Debug for Changelog {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Changelog").finish_non_exhaustive()
    }
}

impl Changelog {
    /// A changelog over a migrated store, walled by the host to `changelog_`.
    pub fn new(store: PluginStore, clock: Clock) -> Self {
        Self { store, clock }
    }

    fn read<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        self.store.read(|c| Ok(f(c)))?
    }

    /// One write; any error rolls it back and comes back typed.
    fn write<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        let mut typed = None;
        let r = self.store.write(|c| {
            f(c).map_err(|e| match e {
                Error::Store(s) => s,
                e => {
                    let msg = e.to_string();
                    typed = Some(e);
                    lilith_store::Error::Refused(msg)
                }
            })
        });
        match (r, typed) {
            (Ok(v), _) => Ok(v),
            (Err(_), Some(e)) => Err(e),
            (Err(e), None) => Err(e.into()),
        }
    }
}
