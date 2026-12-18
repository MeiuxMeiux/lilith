//! W4-03f: the comments search change log. `community_search_log` is append-only with an
//! AUTOINCREMENT `seq`; triggers on `community_comments` append the comment id on every
//! insert and on every update of a searchable or visibility column (body, edit, hide,
//! delete, status, shadow). SQLite has one writer at a time, so `seq` order is commit
//! order and a reader never sees seq k without every committed seq below it.
//! `community_search_marks` keeps, per FTS table, the last seq folded in (absent = 0).
//! Made at runtime with the FTS tables (no migration); when the log is first made it is
//! seeded with every existing comment, so nothing older than the log is missed.

use std::collections::HashSet;

use lilith_store::{params, Conn};

use crate::comments::Result;

/// The most changes one catch-up folds in; the rest wait for the next one.
pub const CATCH_UP_MAX: i64 = 500;

const LOG: &str = "community_search_log";

const SCHEMA: [&str; 4] = [
    "CREATE TABLE IF NOT EXISTS community_search_log (
        seq INTEGER PRIMARY KEY AUTOINCREMENT, comment_id TEXT NOT NULL)",
    "CREATE TABLE IF NOT EXISTS community_search_marks (
        tbl TEXT PRIMARY KEY, seq INTEGER NOT NULL)",
    "CREATE TRIGGER IF NOT EXISTS community_search_log_ins AFTER INSERT ON community_comments
     BEGIN INSERT INTO community_search_log (comment_id) VALUES (NEW.id); END",
    "CREATE TRIGGER IF NOT EXISTS community_search_log_upd
     AFTER UPDATE OF body, edited_at, hidden_at, deleted_at, status, shadow
     ON community_comments
     BEGIN INSERT INTO community_search_log (comment_id) VALUES (NEW.id); END",
];

/// Make the log, marks and triggers if missing; a new log is seeded oldest first.
pub fn ensure(c: &Conn<'_>) -> Result<()> {
    let q = "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1";
    let (had,): (i64,) = c.one(q, [LOG])?;
    if had == 1 {
        return Ok(());
    }
    for sql in SCHEMA {
        c.execute(sql, [])?;
    }
    c.execute(
        "INSERT INTO community_search_log (comment_id) SELECT id FROM community_comments
          ORDER BY COALESCE(edited_at, created_at), id",
        [],
    )?;
    Ok(())
}

/// The last seq folded into `t` (0 if none yet).
pub fn mark(c: &Conn<'_>, t: &str) -> Result<i64> {
    let q = "SELECT seq FROM community_search_marks WHERE tbl = ?1";
    Ok(c.opt::<(i64,)>(q, [t])?.map_or(0, |(s,)| s))
}

/// Record that `t` holds every change up to and including `seq`.
pub fn set_mark(c: &Conn<'_>, t: &str, seq: i64) -> Result<()> {
    c.execute(
        "INSERT INTO community_search_marks (tbl, seq) VALUES (?1, ?2)
         ON CONFLICT (tbl) DO UPDATE SET seq = excluded.seq",
        params![t, seq],
    )?;
    Ok(())
}

/// The newest seq in the log (0 if empty).
pub fn head(c: &Conn<'_>) -> Result<i64> {
    let q = "SELECT COALESCE(MAX(seq), 0) FROM community_search_log";
    Ok(c.one::<(i64,)>(q, [])?.0)
}

/// Changes logged after `t`'s mark.
pub fn pending(c: &Conn<'_>, t: &str) -> Result<i64> {
    let q = "SELECT COUNT(*) FROM community_search_log WHERE seq > ?1";
    Ok(c.one::<(i64,)>(q, [mark(c, t)?])?.0)
}

/// The next at most [`CATCH_UP_MAX`] changes after `t`'s mark: the distinct comment ids
/// (first-seen order) and the last seq covered, or `None` when nothing is pending.
pub fn next_batch(c: &Conn<'_>, t: &str) -> Result<Option<(Vec<String>, i64)>> {
    let rows: Vec<(i64, String)> = c.all(
        "SELECT seq, comment_id FROM community_search_log WHERE seq > ?1
          ORDER BY seq LIMIT ?2",
        params![mark(c, t)?, CATCH_UP_MAX],
    )?;
    let Some(&(last, _)) = rows.last() else {
        return Ok(None);
    };
    let mut seen = HashSet::new();
    let ids = rows
        .into_iter()
        .filter_map(|(_, id)| seen.insert(id.clone()).then_some(id))
        .collect();
    Ok(Some((ids, last)))
}
