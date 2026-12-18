//! lilith-store: SQLite (WAL) storage layer behind one API (PLAN D1, section 6).
//!
//! - [`Store`]: an r2d2 pool; every connection runs WAL, `foreign_keys=ON` and a busy
//!   timeout. Writes run in `BEGIN IMMEDIATE` transactions.
//! - [`Conn`]: the only handle callers get. Typed helpers ([`FromRow`]) and a SQL guard
//!   ([`guard`]) that refuses `DROP`, `TRUNCATE`, `ATTACH` and `DELETE` without `WHERE`.
//! - [`Ulid`]: sortable text ids. [`soft`]: `deleted_at` soft delete and restore.
//!
//! No wipes (AGENTS.md hard rules): there is no API that drops, truncates or deletes a
//! whole table, and the raw `rusqlite::Connection` is never handed out.
//!
//! ```compile_fail
//! let store = lilith_store::Store::memory("nocturne").unwrap();
//! store.drop_table("posts").unwrap(); // no such method
//! ```
//!
//! ```compile_fail
//! let store = lilith_store::Store::memory("nocturne").unwrap();
//! store.write(|c| c.truncate_table("posts")).unwrap(); // no such method on Conn
//! ```
//!
//! ```compile_fail
//! let store = lilith_store::Store::memory("nocturne").unwrap();
//! // the raw connection (and its execute_batch) is not reachable from Conn
//! store.write(|c| c.raw().execute_batch("")).unwrap();
//! ```

pub mod authorizer;
pub mod guard;
mod id;
pub mod migrate;
mod plugin_store;
mod pool;
mod query;
pub mod soft;

pub use id::Ulid;
pub use plugin_store::{AuditEvent, AuditSink, PluginStore};
pub use pool::{Store, StoreConfig};
pub use query::{Conn, FromRow};
pub use rusqlite::{params, types::Value, Row, ToSql};

/// Everything that can go wrong in the store.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("sqlite: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("pool: {0}")]
    Pool(#[from] r2d2::Error),
    #[error("refused by store guard: {0}")]
    Refused(String),
    #[error("bad identifier: {0}")]
    BadIdent(String),
    #[error("bad ulid: {0}")]
    BadUlid(String),
    #[error("not found")]
    NotFound,
}

/// Store result alias.
pub type Result<T> = std::result::Result<T, Error>;
