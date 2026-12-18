//! Plugin SQL wall (card W1-16): a SQLite authorizer on every pooled connection.
//!
//! The hook is installed once per connection ([`install`], from the pool's acquire
//! policy) with that connection's id, and allows everything until a wall is armed for
//! that same connection, so core connections are unaffected, even ones the host opens on
//! the same thread while a plugin's transaction runs (a vault seal reading plugin state,
//! say). [`Conn::walled`] arms it for one plugin prefix while `f` runs: rules in
//! [`decide`] (own `<prefix>*` tables in `main`, `SELECT`, recursive CTEs, [`FUNCTIONS`],
//! FTS5's `PRAGMA data_version`; ATTACH, PRAGMA, `sqlite_*`, schema changes denied).
//!
//! The authorizer runs at prepare time only, so `walled` flushes the statement cache on
//! entry (a statement core prepared unwalled is never reused under the wall) and exit.
//! Limit (review F2): FTS5 caches its own inner statements, which the flush does not reach,
//! so core code never queries a plugin's virtual table unwalled; a foreign `content=` is
//! refused at migration time (migrate/vtab.rs). Connections are defensive (shadow tables
//! read-only to plain SQL, F4).

use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicU64, Ordering};

use rusqlite::hooks::{AuthContext, Authorization};
use rusqlite::Connection;

use crate::query::Conn;
use crate::{Error, Result};

#[path = "authorizer_rules.rs"]
mod rules;
pub(crate) use rules::own;
pub use rules::{decide, FUNCTIONS};

/// Why a walled call failed.
#[derive(Debug, thiserror::Error)]
pub enum WallError {
    /// The authorizer refused the statement; the reason names what was reached for.
    #[error("refused by plugin wall: {0}")]
    Denied(String),
    #[error(transparent)]
    Store(#[from] Error),
}

struct Wall {
    conn: u64,
    prefix: String,
    denied: Option<String>,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

thread_local! {
    static WALL: RefCell<Option<Wall>> = const { RefCell::new(None) };
    /// Set while [`conn_id`] probes: the hook that fires reports its connection id.
    static PROBE: Cell<Option<u64>> = const { Cell::new(None) };
    static PROBING: Cell<bool> = const { Cell::new(false) };
}

/// Install the (idle) hook on a fresh pooled connection, tagged with a fresh id.
pub(crate) fn install(c: &mut Connection) -> rusqlite::Result<()> {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    c.authorizer(Some(move |ctx: AuthContext<'_>| hook(id, &ctx)))
}

fn hook(id: u64, ctx: &AuthContext<'_>) -> Authorization {
    if PROBING.with(Cell::get) {
        PROBE.with(|p| p.set(Some(id)));
        return Authorization::Allow;
    }
    WALL.with(|w| {
        let Ok(mut w) = w.try_borrow_mut() else {
            return Authorization::Deny;
        };
        let Some(wall) = w.as_mut().filter(|w| w.conn == id) else {
            return Authorization::Allow;
        };
        match decide(&wall.prefix, ctx) {
            Ok(()) => Authorization::Allow,
            Err(r) => {
                wall.denied.get_or_insert(r);
                Authorization::Deny
            }
        }
    })
}

/// The id [`install`] gave `c`: prepare a fresh `SELECT 1` and read which hook fired.
/// A connection without the hook (not from the pool) has no id: the wall refuses it.
fn conn_id(c: &Connection) -> std::result::Result<u64, WallError> {
    PROBE.with(|p| p.set(None));
    PROBING.with(|p| p.set(true));
    let r = c.prepare("SELECT 1").map(drop);
    PROBING.with(|p| p.set(false));
    r.map_err(|e| WallError::Store(e.into()))?;
    PROBE
        .with(Cell::take)
        .ok_or_else(|| WallError::Denied("connection has no wall hook".into()))
}

/// Disarms the wall even if `f` panics.
struct Armed;
impl Drop for Armed {
    fn drop(&mut self) {
        WALL.with(|w| *w.borrow_mut() = None);
    }
}

impl Conn<'_> {
    /// Run `f` with the plugin wall armed for `prefix` (must end in `_`); a statement
    /// the authorizer refused comes back as [`WallError::Denied`].
    pub fn walled<T>(
        &self,
        prefix: &str,
        f: impl FnOnce(&Self) -> Result<T>,
    ) -> std::result::Result<T, WallError> {
        if prefix.len() < 2 || !prefix.ends_with('_') {
            return Err(WallError::Denied(format!("bad plugin prefix {prefix:?}")));
        }
        if WALL.with(|w| w.borrow().is_some()) {
            return Err(WallError::Denied("nested plugin wall".into()));
        }
        self.inner.flush_prepared_statement_cache();
        let conn = conn_id(self.inner)?;
        let armed = Armed;
        let wall = Wall {
            conn,
            prefix: prefix.to_string(),
            denied: None,
        };
        WALL.with(|w| *w.borrow_mut() = Some(wall));
        let out = f(self);
        let denied = WALL.with(|w| w.borrow_mut().as_mut().and_then(|w| w.denied.take()));
        drop(armed);
        self.inner.flush_prepared_statement_cache();
        match denied {
            Some(r) => Err(WallError::Denied(r)),
            None => Ok(out?),
        }
    }
}
