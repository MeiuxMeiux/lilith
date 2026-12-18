//! lilith-search (W4-10): one [`Searchable`] trait over FTS5 tables and a [`Search`]
//! registry that fans a query out to every permitted kind and merges ranked hits.
//!
//! User input never reaches `MATCH` raw: [`Expr::parse`] is the only way to build the
//! expression (each term double-quoted, quotes doubled), so `NEAR`, `*`, `(`, `"` are
//! literal words. Rebuilds are additive ([`versioned`]): a NEW table is filled and goes
//! live in the same transaction; old tables stay. Nothing here drops or empties a table.

mod expr;
mod registry;
pub mod versioned;

use serde::Serialize;

pub use expr::{Expr, MAX_QUERY, MAX_TERMS};
pub use registry::{Search, LIMIT};

/// A search failure, as text (sources map their own errors).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

impl From<lilith_store::Error> for Error {
    fn from(e: lilith_store::Error) -> Self {
        Self(e.to_string())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// One ranked hit. `snippet` is plain text (no markup); callers escape on render.
/// `score` is higher-is-better (negated FTS5 bm25), comparable across kinds.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Hit {
    pub kind: String,
    pub id: String,
    pub title: String,
    pub snippet: String,
    pub url: String,
    pub score: f64,
}

/// What one source's rebuild produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Rebuilt {
    pub kind: String,
    /// The table version now live.
    pub version: i64,
    /// Rows indexed into it.
    pub rows: usize,
}

impl Rebuilt {
    pub fn new(kind: &str, version: i64, rows: usize) -> Self {
        let kind = kind.into();
        Self {
            kind,
            version,
            rows,
        }
    }
}

/// Receives each source's rebuild result as it lands.
pub trait Sink {
    fn rebuilt(&mut self, r: Rebuilt);
}

impl Sink for Vec<Rebuilt> {
    fn rebuilt(&mut self, r: Rebuilt) {
        self.push(r);
    }
}

/// One searchable kind (content pages, comments, ...), backed by its own FTS5 table.
pub trait Searchable: Send + Sync {
    /// Stable kind name (`content`, `comments`).
    fn kind(&self) -> &'static str;
    /// Index (or re-index) one item by id from its source rows.
    fn index(&self, id: &str) -> Result<()>;
    /// Drop one item's derived index row (the source row is untouched).
    fn remove(&self, id: &str) -> Result<()>;
    /// Fill a new index from the source rows and switch to it; report into `sink`.
    fn rebuild(&self, sink: &mut dyn Sink) -> Result<()>;
    /// Up to `limit` hits for `expr`, best first; only what the public may see.
    fn query(&self, expr: &Expr, limit: usize) -> Result<Vec<Hit>>;
}

/// FTS5 bm25 (lower is better) as a higher-is-better score.
pub fn score(bm25: f64) -> f64 {
    -bm25
}
