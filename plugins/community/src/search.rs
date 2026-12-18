//! W4-10: comments as one [`Searchable`] kind over their own additive FTS5 tables
//! `community_fts_<n>` (made at runtime; highest complete `n` is live, `lilith_search::
//! versioned`), bodies as plain span text. Fed incrementally off the change log
//! ([`log`]): each query first folds in at most [`CATCH_UP_MAX`] changes past the live
//! table's watermark and advances it (the rest wait for the next query);
//! [`Searchable::index`] does one now. Hidden, held, shadowed and deleted comments stay
//! indexed but a join on their row filters them out (filter, never delete). A rebuild
//! fills `community_fts_<n+1>` in one transaction; the old table is kept.

use lilith_search::{score, versioned, Expr, Hit, Rebuilt, Searchable, Sink};
use lilith_store::{params, Conn};

use crate::comments::{Comments, Result};

#[path = "search_log.rs"]
pub mod log;
pub use log::CATCH_UP_MAX;
#[path = "search_table.rs"]
mod table;
pub use table::plain;
use table::{create, live, put, unput, PREFIX};

/// Fold the next batch of logged changes into the live table; the change count.
fn catch_up(c: &Conn<'_>) -> Result<usize> {
    let t = live(c)?;
    let Some((ids, last)) = log::next_batch(c, &t)? else {
        return Ok(0);
    };
    for id in &ids {
        put(c, &t, id)?;
    }
    log::set_mark(c, &t, last)?;
    Ok(ids.len())
}

/// Fill `community_fts_<n+1>` from every undeleted comment (one transaction); its
/// watermark starts at the log head read in that same transaction.
fn refill(c: &Conn<'_>) -> Result<Rebuilt> {
    log::ensure(c)?;
    let version = versioned::live(c, PREFIX)?.unwrap_or(0) + 1;
    let t = create(c, version)?;
    let q = "SELECT id FROM community_comments WHERE deleted_at IS NULL ORDER BY id";
    let ids: Vec<(String,)> = c.all(q, [])?;
    let rows = ids
        .iter()
        .try_fold(0, |n, (id,)| put(c, &t, id).map(|k| n + k))?;
    log::set_mark(c, &t, log::head(c)?)?;
    Ok(Rebuilt::new("comments", version, rows))
}

/// Visible matches as `json_array(id, node, text, snippet, bm25)`, best first.
fn find(c: &Conn<'_>, expr: &Expr, fetch: i64) -> Result<Vec<(String,)>> {
    let t = live(c)?;
    let sql = format!(
        "SELECT json_array(k.id, k.node_id, {t}.text, snippet({t}, 2, '', '', '…', 12),
                bm25({t}))
           FROM {t} JOIN community_comments k ON k.id = {t}.comment_id
          WHERE {t} MATCH ?1 AND k.status = 'visible' AND k.hidden_at IS NULL
            AND k.shadow = 0 AND k.deleted_at IS NULL
          ORDER BY bm25({t}), k.id LIMIT ?2"
    );
    Ok(c.all(&sql, params![expr.as_str(), fetch])?)
}

/// The comments search source.
#[derive(Debug, Clone)]
pub struct CommentSearch(pub Comments);

impl CommentSearch {
    fn w<T>(&self, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> lilith_search::Result<T> {
        self.0
            .write(f)
            .map_err(|e| lilith_search::Error(e.to_string()))
    }

    /// One catch-up step outside a query; the number of comments reindexed.
    pub fn catch_up(&self) -> lilith_search::Result<usize> {
        self.w(catch_up)
    }

    /// Logged changes not yet in the live table (ops and tests; never in a hit list).
    pub fn pending(&self) -> lilith_search::Result<i64> {
        self.w(|c| log::pending(c, &live(c)?))
    }
}

impl Searchable for CommentSearch {
    fn kind(&self) -> &'static str {
        "comments"
    }

    fn index(&self, id: &str) -> lilith_search::Result<()> {
        self.w(|c| put(c, &live(c)?, id)).map(drop)
    }

    fn remove(&self, id: &str) -> lilith_search::Result<()> {
        self.w(|c| unput(c, &live(c)?, id)).map(drop)
    }

    fn rebuild(&self, sink: &mut dyn Sink) -> lilith_search::Result<()> {
        sink.rebuilt(self.w(refill)?);
        Ok(())
    }

    /// Catches up first (a write), then reads with the visibility join.
    fn query(&self, expr: &Expr, limit: usize) -> lilith_search::Result<Vec<Hit>> {
        let fetch = i64::try_from(limit).unwrap_or(i64::MAX);
        let rows = self.w(|c| catch_up(c).and_then(|_| find(c, expr, fetch)))?;
        type Row = (String, String, String, String, f64);
        let parse = |(j,): &(String,)| serde_json::from_str::<Row>(j).ok();
        Ok(rows
            .iter()
            .filter_map(parse)
            .map(|(id, node, text, snippet, rank)| Hit {
                kind: self.kind().into(),
                title: text.chars().take(80).collect(),
                url: format!("/p/community/c/{node}#c-{id}"),
                id,
                snippet,
                score: score(rank),
            })
            .collect())
    }
}
