//! The comments FTS tables themselves: create a version, find the live one, and
//! replace or drop one comment's derived row (never the comment).

use lilith_search::versioned;
use lilith_skin::render::Span;
use lilith_store::{params, Conn};

use super::log;
use crate::comments::Result;

pub const PREFIX: &str = "community_fts";

pub fn create(c: &Conn<'_>, n: i64) -> Result<String> {
    let t = versioned::table(PREFIX, n);
    let sql = format!(
        "CREATE VIRTUAL TABLE IF NOT EXISTS {t} USING fts5(comment_id UNINDEXED, \
         stamp UNINDEXED, text, tokenize = 'unicode61 remove_diacritics 2')"
    );
    c.execute(&sql, [])?;
    Ok(t)
}

/// The live table, creating version 1 (and the change log) on first use.
pub fn live(c: &Conn<'_>) -> Result<String> {
    log::ensure(c)?;
    match versioned::live(c, PREFIX)? {
        Some(n) => Ok(versioned::table(PREFIX, n)),
        None => create(c, 1),
    }
}

/// A stored body (span JSON) as plain text; malformed gives "".
pub fn plain(body: &str) -> String {
    let spans: Vec<Span> = serde_json::from_str(body).unwrap_or_default();
    let text: String = spans.iter().map(|s| s.text.as_str()).collect();
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Replace `id`'s row in `t` (the derived row only; nothing for a deleted comment).
pub fn put(c: &Conn<'_>, t: &str, id: &str) -> Result<usize> {
    unput(c, t, id)?;
    let row: Option<(String, i64)> = c.opt(
        "SELECT body, COALESCE(edited_at, created_at) FROM community_comments
         WHERE id = ?1 AND deleted_at IS NULL",
        [id],
    )?;
    let Some((body, stamp)) = row else {
        return Ok(0);
    };
    let sql = format!("INSERT INTO {t} (comment_id, stamp, text) VALUES (?1, ?2, ?3)");
    Ok(c.execute(&sql, params![id, stamp, plain(&body)])?)
}

pub fn unput(c: &Conn<'_>, t: &str, id: &str) -> Result<usize> {
    Ok(c.execute(&format!("DELETE FROM {t} WHERE comment_id = ?1"), [id])?)
}
