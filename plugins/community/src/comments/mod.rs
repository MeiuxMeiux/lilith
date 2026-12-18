//! Nested comments on any content node (card N7-01). Own tables only: the node tree
//! is reached through host-wired [`Ports`] (lineage = existence + ancestors), the
//! author is checked live (A2-09 member), mentions resolve through the host's
//! handle-skeleton lookup. Bodies are a RichText span subset rendered by the skin.
//! Nothing is ever deleted: soft delete scrubs by UPDATE and keeps the thread shape.
//! W4-04: a prompt-injection scan before store ([`Injection`]), a materialized path per
//! comment and [`Comments::tree`] (one query, top roots a few levels deep).

mod body;
mod config;
mod edit;
mod error;
mod limit;
mod post;
mod read;
mod scan;
mod switch;
mod thread;
mod tree;

use std::fmt;
use std::sync::atomic::AtomicU64;
use std::sync::Arc;

pub use body::{Body, MAX_CHARS, MAX_SPANS, TOMBSTONE};
pub use config::{DEFAULT_DEPTH, DEFAULT_EDIT_MS};
pub use edit::Revision;
pub use error::{Error, Result};
pub use limit::Limiter;
pub use post::NewComment;
pub use scan::{flagged, fold, Injection, MARKERS, TOKENS};
pub use thread::{Comment, Thread};
pub use tree::{TreeNode, MAX_DEPTH, MAX_NODES, ROOTS};

use lilith_store::{Conn, Store};

use crate::moderation::ModState;

/// Milliseconds since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;
/// A node and its ancestors, nearest first; `None` when the node does not exist.
/// Host-wired to content's public tree API (no FK, no read of content tables).
pub type Lineage = Arc<dyn Fn(&str) -> Option<Vec<String>> + Send + Sync>;
/// Live member check (A2-09: active account with the member role, read every call).
pub type IsMember = Arc<dyn Fn(&str) -> bool + Send + Sync>;
/// `@handle` -> member id, host-wired to the A2-09 confusable-skeleton lookup.
pub type ResolveHandle = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;
/// K1-09 bot check on the post's proof token (FormGuard / PoW), host-wired.
pub type BotCheck = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Everything the host wires in.
#[derive(Clone)]
pub struct Ports {
    pub clock: Clock,
    pub lineage: Lineage,
    pub is_member: IsMember,
    pub resolve: ResolveHandle,
    pub bot_check: BotCheck,
}

/// The comments handle. Cheap to clone.
#[derive(Clone)]
pub struct Comments {
    store: Store,
    pub(crate) ports: Ports,
    limiter: Arc<Limiter>,
    pub(crate) moderation: Option<Arc<ModState>>,
    /// Statements issued by [`Comments::tree`] (W4-04 one-query test).
    stmts: Arc<AtomicU64>,
}

impl fmt::Debug for Ports {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ports").finish_non_exhaustive()
    }
}

impl fmt::Debug for Comments {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Comments").finish_non_exhaustive()
    }
}

impl Comments {
    /// Comments over a migrated store. Posts: 5 per author a minute.
    pub fn new(store: Store, ports: Ports) -> Self {
        let limiter = Arc::new(Limiter::new(5, 60_000, ports.clock.clone()));
        Self {
            store,
            ports,
            limiter,
            moderation: None,
            stmts: Arc::default(),
        }
    }

    /// Replace the post rate limiter.
    pub fn with_limiter(mut self, l: Limiter) -> Self {
        self.limiter = Arc::new(l);
        self
    }

    pub(crate) fn now(&self) -> i64 {
        (self.ports.clock)()
    }

    pub(crate) fn lineage(&self, node: &str) -> Result<Vec<String>> {
        (self.ports.lineage)(node).ok_or_else(|| Error::NoNode(node.into()))
    }

    pub(crate) fn read<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        self.store.read(|c| Ok(f(c)))?
    }

    /// One write; any error rolls it back and comes back typed.
    pub(crate) fn write<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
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
