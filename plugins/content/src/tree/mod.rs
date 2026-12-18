//! The content tree (card C6-01): `content_nodes` (area/page/section/post) with slugs
//! unique per parent (case-folded), sibling ordering, cycle-safe moves, status
//! (draft/scheduled/published/archived; archive, never delete), scheduled publish via
//! the `content.publish` job, and per-node settings inherited from the nearest ancestor.
//!
//! [`Tree`] runs over the host's `Store` (own `content_` tables only) and an injected
//! [`Clock`]; every multi-step change runs in one `BEGIN IMMEDIATE` write.

mod moves;
mod nodes;
mod observe;
mod settings;
mod status;
mod types;

use std::fmt;
use std::sync::Arc;

use lilith_store::{Conn, Store};

pub use observe::Observer;
pub use settings::Resolved;
pub use status::{tick_key, PUBLISH_JOB};
pub use types::{Kind, Node, Status};

/// Milliseconds since the Unix epoch; injected so tests never sleep.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The real clock.
pub fn system_clock() -> Clock {
    Arc::new(|| {
        let d = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default();
        i64::try_from(d.as_millis()).unwrap_or(i64::MAX)
    })
}

/// Content tree errors. Every refusal is typed; nothing panics.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("content store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("node {0} not found")]
    NotFound(String),
    #[error("moving {node} under {parent} would create a cycle")]
    Cycle { node: String, parent: String },
    #[error("slug {slug:?} is already used under this parent")]
    SlugTaken { slug: String },
    #[error("bad slug {0:?}: 1-96 letters, digits, '-' or '_'")]
    BadSlug(String),
    #[error("bad setting key {0:?}: 1-64 of a-z, 0-9, '.', '_' or '-'")]
    BadKey(String),
    #[error("cannot go from {from} to {to}")]
    Transition { from: Status, to: Status },
    #[error("node {0} still holds a {{{{fill:...}}}} placeholder; fill it before publishing")]
    Unfilled(String),
}

/// Content result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// The tree handle. Cheap to clone.
#[derive(Clone)]
pub struct Tree {
    store: Store,
    clock: Clock,
    observer: Option<Observer>,
}

impl fmt::Debug for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Tree").finish_non_exhaustive()
    }
}

impl Tree {
    /// A tree over a store whose database already ran the plugin's migrations.
    pub fn new(store: Store, clock: Clock) -> Self {
        Self {
            store,
            clock,
            observer: None,
        }
    }

    fn now(&self) -> i64 {
        (self.clock)()
    }

    /// One `BEGIN IMMEDIATE` write; any error (typed or store) rolls it back.
    fn write<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        let mut typed = None;
        let r = self.store.write(|c| match f(c) {
            Ok(v) => Ok(v),
            Err(Error::Store(e)) => Err(e),
            Err(e) => {
                typed = Some(e);
                Err(lilith_store::Error::Refused("content: rolled back".into()))
            }
        });
        match (r, typed) {
            (_, Some(e)) => Err(e),
            (r, None) => Ok(r?),
        }
    }

    /// One read transaction.
    fn read<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        self.store.read(|c| Ok(f(c)))?
    }
}

/// Map a unique-index violation on the slug to [`Error::SlugTaken`].
fn slug_err(e: Error, slug: &str) -> Error {
    match e {
        Error::Store(s) if s.to_string().contains("content_nodes.parent_id") => {
            Error::SlugTaken { slug: slug.into() }
        }
        e => e,
    }
}

/// Validate a slug and return its case-folded key.
fn slug_key(slug: &str) -> Result<String> {
    let n = slug.chars().count();
    let ok = (1..=96).contains(&n)
        && slug
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    if !ok {
        return Err(Error::BadSlug(slug.into()));
    }
    Ok(slug.to_lowercase())
}
