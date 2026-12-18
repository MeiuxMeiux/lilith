//! The item store over the host's walled handle: upsert pages by source id (authors
//! hashed, a tombstone body never overwrites a stored one), read rows back, search the
//! FTS5 index. The index follows `dantalion_items` through triggers (migration 0001).

use std::sync::Arc;

use crate::item::{author_hash, is_tombstone, RawItem};
pub use crate::row::ItemRow;
use crate::row::{row, rows, ROW};
use crate::Result;
use lilith_search::Expr;
use lilith_store::{params, Conn, PluginStore};

/// Milliseconds since the epoch (tests pass a hand-advanced clock).
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

const UPSERT: &str = "INSERT INTO dantalion_items (id, kind, community, thread_id, parent_id,
    author_hash, title, body, score, created_at, fetched_at, source)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
    ON CONFLICT (id) DO UPDATE SET score = excluded.score, fetched_at = excluded.fetched_at,
      source = excluded.source,
      title = CASE WHEN excluded.title = '' THEN title ELSE excluded.title END,
      body = CASE WHEN ?13 THEN body ELSE excluded.body END";

/// Upsert `items` from `source` inside the caller's transaction; the count written.
pub(crate) fn put(
    c: &Conn<'_>,
    source: &str,
    now: i64,
    items: &[RawItem],
) -> lilith_store::Result<usize> {
    for i in items {
        c.execute(
            UPSERT,
            params![
                i.id,
                i.kind.as_str(),
                i.community,
                i.thread,
                i.parent,
                author_hash(i.author.as_deref()),
                i.title,
                i.body,
                i.score,
                i.created,
                now,
                source,
                is_tombstone(&i.body)
            ],
        )?;
    }
    Ok(items.len())
}

/// The archive: items, watches and cursors under one walled handle.
#[derive(Clone)]
pub struct Archive {
    pub(crate) store: PluginStore,
    pub(crate) clock: Clock,
}

impl std::fmt::Debug for Archive {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Archive")
            .field("store", &self.store)
            .finish()
    }
}

impl Archive {
    /// Over the host's walled handle (prefix `dantalion_`) and a millisecond clock.
    pub fn new(store: PluginStore, clock: Clock) -> Self {
        Self { store, clock }
    }

    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    /// One item by source id.
    pub fn item(&self, id: &str) -> Result<Option<ItemRow>> {
        let q = format!("{ROW} WHERE id = ?1");
        let j: Option<(String,)> = self.store.read(|c| c.opt(&q, [id]))?;
        Ok(j.and_then(|(j,)| row(&j)))
    }

    /// Item count, for one community or all.
    pub fn count(&self, community: Option<&str>) -> Result<i64> {
        let q = "SELECT count(*) FROM dantalion_items WHERE ?1 IS NULL OR community = ?1";
        Ok(self.store.read(|c| c.one::<(i64,)>(q, [community]))?.0)
    }

    /// Up to `limit` full-text matches, best first, optionally in one community.
    pub fn search(&self, expr: &Expr, community: Option<&str>, limit: i64) -> Result<Vec<ItemRow>> {
        let q = format!(
            "{ROW} JOIN (SELECT rowid AS r, rank AS k FROM dantalion_fts
               WHERE dantalion_fts = ?1) ON r = seq
             WHERE ?2 IS NULL OR community = ?2 ORDER BY k, seq LIMIT ?3"
        );
        let v = self
            .store
            .read(|c| c.all(&q, params![expr.as_str(), community, limit]))?;
        Ok(rows(v))
    }
}
