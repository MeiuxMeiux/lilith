//! Discover (card C6-06): feeds (RSS 2.0, Atom, JSON Feed 1.1), FTS5 search, sitemap
//! and tag pages over PUBLISHED content only.
//!
//! Visibility is one recursive query ([`visible`]): a node shows only if it and every
//! ancestor are `published`, so drafts, scheduled and archived nodes (and anything
//! under them) never reach any output. Absolute URLs come only from [`Base`].

pub mod date;
mod entries;
mod feeds;
pub mod fts;
mod json_feed;
pub mod meta;
mod routes;
pub mod search;
pub mod searchable;
mod sitemap;
pub mod tags;
pub mod text;
pub mod url;
pub mod xml;

use std::fmt;
use std::sync::Arc;

use lilith_store::{Conn, Store};

use crate::tree::Clock;
pub use entries::{body, doc, menu, visible, Entry};
pub use feeds::Scope;
pub use meta::{listings, Listing};
pub use routes::router;
pub use search::{Hit, Window};
pub use url::Base;

/// Discover errors; nothing panics.
#[derive(Debug, thiserror::Error)]
pub enum DiscoverError {
    #[error("content store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("bad base URL {0:?}: want http(s)://host[/prefix], lowercase")]
    BadBase(String),
    #[error("bad tag {0:?}: 1-48 letters, digits, '-' or '_'")]
    BadTag(String),
    #[error("node {0} not found")]
    NoNode(String),
    #[error("{0} is not a visible area")]
    NoArea(String),
}

pub type Result<T> = std::result::Result<T, DiscoverError>;

/// Site settings for discover output.
#[derive(Debug, Clone)]
pub struct Cfg {
    pub base: Base,
    pub title: String,
    /// Newest posts per feed.
    pub feed_items: usize,
    /// Most search hits returned.
    pub search_cap: usize,
}

impl Cfg {
    /// Defaults: 50 feed items, 20 search hits.
    pub fn new(base: Base, title: &str) -> Self {
        Self {
            base,
            title: title.into(),
            feed_items: 50,
            search_cap: 20,
        }
    }
}

/// The discover handle over the host's store. Cheap to clone.
#[derive(Clone)]
pub struct Discover {
    store: Store,
    clock: Clock,
    cfg: Arc<Cfg>,
    window: Arc<Window>,
}

impl fmt::Debug for Discover {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Discover")
            .field("cfg", &self.cfg)
            .finish_non_exhaustive()
    }
}

impl Discover {
    /// Discover over a migrated store; search route limited to 60 requests a minute.
    pub fn new(store: Store, clock: Clock, cfg: Cfg) -> Self {
        let window = Arc::new(Window::new(60, 60_000, clock.clone()));
        Self {
            store,
            clock,
            cfg: Arc::new(cfg),
            window,
        }
    }

    /// Replace the search route's rate limit window.
    pub fn with_window(mut self, window: Window) -> Self {
        self.window = Arc::new(window);
        self
    }

    pub fn cfg(&self) -> &Cfg {
        &self.cfg
    }

    fn read<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        self.store.read(|c| Ok(f(c)))?
    }

    /// One write; any error rolls it back.
    fn write<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        Ok(self.store.write(|c| {
            f(c).map_err(|e| match e {
                DiscoverError::Store(s) => s,
                e => lilith_store::Error::Refused(e.to_string()),
            })
        })?)
    }
}
