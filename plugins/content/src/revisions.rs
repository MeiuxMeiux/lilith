//! Revision history (card C6-02). `content_revisions` is append-only: there is no
//! update or delete here. Restoring copies an old body into a NEW revision, so history
//! is never rewritten. Bodies are JSON arrays of blocks (see [`crate::blocks`]).

use std::fmt;

use lilith_store::{params, Conn, Store};
use serde_json::Value;

use crate::revisions_rows::{body_of, from_row, get_in, Row, COLS};
use crate::tree::Clock;

/// Largest stored body (bytes of JSON) and block count per revision.
pub const MAX_BODY: usize = 1 << 20;
pub const MAX_BLOCKS: usize = 2000;

/// Revision errors; a typed error rolls the write back.
#[derive(Debug, thiserror::Error)]
pub enum RevError {
    #[error("content store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("node {0} not found")]
    NodeNotFound(String),
    #[error("revision {rev} of node {node} not found")]
    NotFound { node: String, rev: i64 },
    #[error("bad revision body: {0}")]
    BadBody(String),
}

type Result<T> = std::result::Result<T, RevError>;

/// One stored revision.
#[derive(Debug, Clone, PartialEq)]
pub struct Revision {
    pub node_id: String,
    pub rev: i64,
    pub blocks: Vec<Value>,
    pub author: String,
    pub restored_from: Option<i64>,
    pub created_at: i64,
}

/// The revision store. Cheap to clone.
#[derive(Clone)]
pub struct Revisions {
    store: Store,
    clock: Clock,
}

impl fmt::Debug for Revisions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Revisions").finish_non_exhaustive()
    }
}

impl Revisions {
    /// Revisions over a store whose database ran the plugin's migrations.
    pub fn new(store: Store, clock: Clock) -> Self {
        Self { store, clock }
    }

    /// Append a revision of `node` with these blocks.
    pub fn save(&self, node: &str, blocks: &[Value], author: &str) -> Result<Revision> {
        let body = body_of(blocks)?;
        self.write(|c| self.append(c, node, &body, author, None))
    }

    /// Restore `rev` as a new revision (history is unchanged).
    pub fn restore(&self, node: &str, rev: i64, author: &str) -> Result<Revision> {
        self.write(|c| {
            let old = get_in(c, node, rev)?;
            let body = body_of(&old.blocks)?;
            self.append(c, node, &body, author, Some(rev))
        })
    }

    /// One revision.
    pub fn get(&self, node: &str, rev: i64) -> Result<Revision> {
        self.store.read(|c| Ok(get_in(c, node, rev)))?
    }

    /// Every revision of `node`, oldest first.
    pub fn history(&self, node: &str) -> Result<Vec<Revision>> {
        let sql = format!("SELECT {COLS} FROM content_revisions WHERE node_id = ?1 ORDER BY rev");
        let rows: Vec<Row> = self.store.read(|c| c.all(&sql, params![node]))?;
        rows.into_iter().map(from_row).collect()
    }

    fn append(
        &self,
        c: &Conn<'_>,
        node: &str,
        body: &str,
        author: &str,
        from: Option<i64>,
    ) -> Result<Revision> {
        let n: Option<(i64,)> =
            c.opt("SELECT 1 FROM content_nodes WHERE id = ?1", params![node])?;
        n.ok_or_else(|| RevError::NodeNotFound(node.into()))?;
        let (rev,): (i64,) = c.one(
            "SELECT COALESCE(MAX(rev), 0) + 1 FROM content_revisions WHERE node_id = ?1",
            params![node],
        )?;
        c.execute(
            &format!("INSERT INTO content_revisions ({COLS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6)"),
            params![node, rev, body, author, from, (self.clock)()],
        )?;
        get_in(c, node, rev)
    }

    /// One `BEGIN IMMEDIATE` write; any error rolls it back.
    fn write<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
        let mut typed = None;
        let r = self.store.write(|c| match f(c) {
            Ok(v) => Ok(v),
            Err(RevError::Store(e)) => Err(e),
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
}
