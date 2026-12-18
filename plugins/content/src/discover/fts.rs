//! The FTS5 search index. `content_fts_ptr` (one row) names the live table
//! `content_fts_<n>`. [`Discover::sync`] brings the live table up to date (the
//! `content.publish` job runs it after each publish sweep); [`Discover::rebuild`] is
//! additive: it creates `content_fts_<n+1>`, fills it, then swaps the pointer in the
//! same transaction. Old tables are kept, never dropped.
//!
//! Only visible nodes are indexed; a node that stops being visible has its derived
//! index row removed by rowid (the content row itself is untouched). Search also
//! re-checks visibility, so nothing leaks between sweeps.

use std::collections::BTreeMap;

use lilith_store::{params, Conn};

use super::{doc, visible, Discover, Entry, Result};

/// The live table name for version `n` (an integer, never user text).
pub fn table(n: i64) -> String {
    format!("content_fts_{n}")
}

/// The live version, if an index exists yet.
pub fn current(c: &Conn<'_>) -> Result<Option<i64>> {
    let v: Option<(i64,)> = c.opt("SELECT version FROM content_fts_ptr WHERE id = 1", [])?;
    Ok(v.map(|(n,)| n))
}

fn create(c: &Conn<'_>, n: i64) -> Result<()> {
    let sql = format!(
        "CREATE VIRTUAL TABLE {} USING fts5(node_id UNINDEXED, stamp UNINDEXED, \
         title, summary, body, tokenize = 'unicode61 remove_diacritics 2')",
        table(n)
    );
    c.execute(&sql, [])?;
    Ok(())
}

/// What changes the indexed text: node row, latest revision, own summary setting.
fn stamp(c: &Conn<'_>, e: &Entry) -> Result<String> {
    let (rev, set): (i64, i64) = c.one(
        "SELECT (SELECT COALESCE(MAX(rev), 0) FROM content_revisions WHERE node_id = ?1),
          (SELECT COALESCE(MAX(updated_at), 0) FROM content_settings
           WHERE node_id = ?1 AND key = 'summary')",
        params![e.id],
    )?;
    Ok(format!("{}:{rev}:{set}", e.updated))
}

fn insert(c: &Conn<'_>, t: &str, e: &Entry, stamp: &str) -> Result<()> {
    let (summary, body) = doc(c, &e.id)?;
    let sql = format!(
        "INSERT INTO {t} (node_id, stamp, title, summary, body) VALUES (?1, ?2, ?3, ?4, ?5)"
    );
    c.execute(&sql, params![e.id, stamp, e.title, summary, body])?;
    Ok(())
}

/// Rows added/refreshed and removed by one sync.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Synced {
    pub indexed: usize,
    pub removed: usize,
}

impl Discover {
    /// Bring the live index up to date with visible content (creates version 1 first).
    pub fn sync(&self) -> Result<Synced> {
        let now = (self.clock)();
        self.write(|c| {
            let n = match current(c)? {
                Some(n) => n,
                None => {
                    create(c, 1)?;
                    c.execute(
                        "INSERT INTO content_fts_ptr (id, version, swapped_at) VALUES (1, 1, ?1)",
                        params![now],
                    )?;
                    1
                }
            };
            let t = table(n);
            let rows: Vec<(i64, String, String)> =
                c.all(&format!("SELECT rowid, node_id, stamp FROM {t}"), [])?;
            let mut have: BTreeMap<String, (i64, String)> =
                rows.into_iter().map(|(r, id, s)| (id, (r, s))).collect();
            let mut out = Synced::default();
            let remove = format!("DELETE FROM {t} WHERE rowid = ?1");
            for e in visible(c)? {
                let s = stamp(c, &e)?;
                match have.remove(&e.id) {
                    Some((_, old)) if old == s => continue,
                    Some((rowid, _)) => {
                        c.execute(&remove, params![rowid])?;
                    }
                    None => {}
                }
                insert(c, &t, &e, &s)?;
                out.indexed += 1;
            }
            for (rowid, _) in have.into_values() {
                out.removed += c.execute(&remove, params![rowid])?;
            }
            Ok(out)
        })
    }

    /// Build `content_fts_<n+1>` from visible content and swap the pointer to it. The
    /// previous table stays in place. Returns the new version.
    pub fn rebuild(&self) -> Result<i64> {
        let now = (self.clock)();
        self.write(|c| {
            let next = current(c)?.unwrap_or(0) + 1;
            create(c, next)?;
            let t = table(next);
            for e in visible(c)? {
                let s = stamp(c, &e)?;
                insert(c, &t, &e, &s)?;
            }
            c.execute(
                "INSERT INTO content_fts_ptr (id, version, swapped_at) VALUES (1, ?1, ?2)
                 ON CONFLICT (id) DO UPDATE SET version = excluded.version,
                 swapped_at = excluded.swapped_at",
                params![next, now],
            )?;
            Ok(next)
        })
    }

    /// The live index version, if any.
    pub fn index_version(&self) -> Result<Option<i64>> {
        self.read(current)
    }
}
