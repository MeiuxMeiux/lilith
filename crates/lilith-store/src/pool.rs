//! Connection pool and per-connection policy.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use r2d2::{CustomizeConnection, Pool};
use r2d2_sqlite::SqliteConnectionManager;
use rusqlite::{Connection, OpenFlags, TransactionBehavior};

use crate::query::Conn;
use crate::Result;

/// Pool and connection tuning. Defaults suit a small single-host server.
#[derive(Debug, Clone)]
pub struct StoreConfig {
    pub max_connections: u32,
    pub busy_timeout: Duration,
}

impl Default for StoreConfig {
    fn default() -> Self {
        Self {
            max_connections: 8,
            busy_timeout: Duration::from_secs(5),
        }
    }
}

#[derive(Debug)]
struct Policy {
    busy_timeout: Duration,
}

impl CustomizeConnection<Connection, rusqlite::Error> for Policy {
    fn on_acquire(&self, c: &mut Connection) -> std::result::Result<(), rusqlite::Error> {
        c.busy_timeout(self.busy_timeout)?;
        // In-memory databases report "memory" and ignore WAL; files switch to WAL.
        c.pragma_update_and_check(None, "journal_mode", "WAL", |_| Ok(()))?;
        c.pragma_update(None, "foreign_keys", true)?;
        c.pragma_update(None, "synchronous", "NORMAL")?;
        // Shadow tables (FTS5 `_data` etc.) are read-only to plain SQL (review F4).
        c.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_DEFENSIVE, true)?;
        crate::authorizer::install(c)?;
        Ok(())
    }
}

/// A pooled SQLite store. Cheap to clone; clones share the pool.
#[derive(Debug, Clone)]
pub struct Store {
    pool: Pool<SqliteConnectionManager>,
}

static MEM_SEQ: AtomicU64 = AtomicU64::new(0);

impl Store {
    /// Open (or create) a database file with default policy.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::open_with(path, StoreConfig::default())
    }

    /// Open (or create) a database file with explicit tuning.
    pub fn open_with(path: impl AsRef<Path>, cfg: StoreConfig) -> Result<Self> {
        Self::build(SqliteConnectionManager::file(path), cfg)
    }

    /// A private shared-cache in-memory database (tests, scratch). `name` only labels
    /// it; every call gets a fresh, unique database.
    pub fn memory(name: &str) -> Result<Self> {
        let n = MEM_SEQ.fetch_add(1, Ordering::Relaxed);
        let uri = format!(
            "file:lilith-{name}-{}-{n}?mode=memory&cache=shared",
            std::process::id()
        );
        let flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let mgr = SqliteConnectionManager::file(uri).with_flags(flags);
        // Keep one idle connection so the shared in-memory database stays alive.
        Self::build(mgr, StoreConfig::default())
    }

    fn build(mgr: SqliteConnectionManager, cfg: StoreConfig) -> Result<Self> {
        let pool = Pool::builder()
            .max_size(cfg.max_connections.max(1))
            .min_idle(Some(1))
            .idle_timeout(None)
            // No reaper: r2d2's default 30-minute max_lifetime schedules a fixed-rate job
            // that keeps the pool's 3 worker threads alive after the last Store drops.
            .max_lifetime(None)
            .connection_customizer(Box::new(Policy {
                busy_timeout: cfg.busy_timeout,
            }))
            .build(mgr)?;
        Ok(Self { pool })
    }

    /// Run read-only work on a pooled connection (a deferred transaction, so reads
    /// see one consistent snapshot).
    pub fn read<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        self.tx(TransactionBehavior::Deferred, false, f)
    }

    /// Run write work in a `BEGIN IMMEDIATE` transaction; commits on `Ok`, rolls back
    /// on `Err` or panic.
    pub fn write<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        self.tx(TransactionBehavior::Immediate, true, f)
    }

    fn tx<T>(
        &self,
        b: TransactionBehavior,
        writable: bool,
        f: impl FnOnce(&Conn<'_>) -> Result<T>,
    ) -> Result<T> {
        let mut c = self.pool.get()?;
        let tx = c.transaction_with_behavior(b)?;
        let out = f(&Conn::new(&tx, writable))?;
        tx.commit()?;
        Ok(out)
    }

    /// A single pragma value as text, for diagnostics (`journal_mode`, `foreign_keys`).
    pub fn pragma(&self, name: &str) -> Result<String> {
        crate::guard::ident(name)?;
        let c = self.pool.get()?;
        let v: rusqlite::types::Value = c.pragma_query_value(None, name, |r| r.get(0))?;
        Ok(match v {
            rusqlite::types::Value::Integer(i) => i.to_string(),
            rusqlite::types::Value::Text(s) => s,
            other => format!("{other:?}"),
        })
    }
}
