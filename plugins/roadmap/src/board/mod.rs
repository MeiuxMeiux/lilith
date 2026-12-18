//! The board over the host-built walled store handle (`roadmap_` prefix,
//! SECURITY-REVIEW-1 P9); membership is the host's [`IsMember`] port: items from cards and requests, status and
//! visibility changes, optional member voting. Every public read goes through
//! [`Board::public_items`], the single visibility gate (`visibility = 'public'` and
//! not archived); private is the default everywhere.

mod item;
mod items;
mod limit;
mod origin;
mod votes;

use std::fmt;
use std::sync::Arc;

pub use item::Item;
use item::COLS;
use lilith_store::{Conn, PluginStore};
pub use limit::Limiter;
pub use origin::{Linked, MAX_ORIGIN};

/// Milliseconds since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;
/// Live member check (host-wired to A2-09: an active account with the member role,
/// read from the database on every call). Never a token claim.
pub type IsMember = Arc<dyn Fn(&str) -> bool + Send + Sync>;

/// Board errors; nothing panics.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("roadmap store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("item {0} not found")]
    NoItem(String),
    #[error("voting is off")]
    VotingOff,
    #[error("only signed-in members can vote")]
    NotMember,
    #[error("already voted")]
    Duplicate,
    #[error("too many votes, try later")]
    RateLimited,
    #[error("bad request: {0}")]
    Bad(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

/// The board handle. Cheap to clone.
#[derive(Clone)]
pub struct Board {
    store: PluginStore,
    clock: Clock,
    is_member: IsMember,
    limiter: Arc<Limiter>,
    search: Arc<Limiter>,
}

impl fmt::Debug for Board {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Board").finish_non_exhaustive()
    }
}

impl Board {
    /// A board over a migrated store. Votes: 10 per member a minute; the search
    /// route: 60 requests a minute.
    pub fn new(store: PluginStore, clock: Clock, is_member: IsMember) -> Self {
        let limiter = Arc::new(Limiter::new(10, 60_000, clock.clone()));
        let search = Arc::new(Limiter::new(60, 60_000, clock.clone()));
        Self {
            store,
            clock,
            is_member,
            limiter,
            search,
        }
    }

    /// Replace the search route's rate limiter (one shared key).
    pub fn with_search_limiter(mut self, l: Limiter) -> Self {
        self.search = Arc::new(l);
        self
    }

    pub(crate) fn admit_search(&self) -> bool {
        self.search.admit("search")
    }

    /// Replace the vote rate limiter.
    pub fn with_limiter(mut self, l: Limiter) -> Self {
        self.limiter = Arc::new(l);
        self
    }

    /// Public items (visibility public, not archived), by status order then id.
    pub fn public_items(&self) -> Result<Vec<Item>> {
        let sql = format!(
            "SELECT {COLS} FROM roadmap_items
             WHERE visibility = 'public' AND status != 'archived' ORDER BY id"
        );
        self.read(|c| Ok(c.all(&sql, [])?))
    }

    /// Every item, private included (admin view; never wired to a public route).
    pub fn all_items(&self) -> Result<Vec<Item>> {
        let sql = format!("SELECT {COLS} FROM roadmap_items ORDER BY id");
        self.read(|c| Ok(c.all(&sql, [])?))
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
