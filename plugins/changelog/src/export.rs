//! Read-only support export (`lilith export support`): one JSON object per visible entry
//! of a PUBLISHED release (drafts and the unreleased bucket stay out), overrides applied,
//! superseded and hidden entries left out, like the public read model. Built by SQLite's
//! `json_object` so the CLI can include this file without the plugin's web stack.
//! `title` is the entry text's first line, `body` the rest (often empty); card ids stay
//! out. `published` is unix ms (UTC); `date` is the release's own date text.

use lilith_store::{Conn, Result};
use serde_json::Value;

/// The table this export reads; absent = the plugin is off on this site.
pub const TABLE: &str = "changelog_entries";

const SQL: &str = "SELECT json_object(
    'id', e.id, 'version', r.version, 'date', r.date, 'published', r.published_at,
    'kind', e.kind, 'scope', e.scope, 'text', COALESCE(o.text, e.text))
  FROM changelog_entries e
  JOIN changelog_releases r ON r.version = e.release
  LEFT JOIN changelog_overrides o ON o.entry_id = e.id
  WHERE e.superseded = 0 AND COALESCE(o.hidden, 0) = 0
    AND r.published_at IS NOT NULL AND r.published_at >= ?1
  ORDER BY r.sort_key DESC, e.seq";

/// Entries of releases published at or after `since_ms` (0 = all), newest release first.
pub fn rows(c: &Conn<'_>, since_ms: i64) -> Result<Vec<Value>> {
    let raw: Vec<(String,)> = c.all(SQL, [since_ms])?;
    Ok(raw.into_iter().filter_map(|(j,)| split(&j)).collect())
}

/// `text` becomes `title` (first line) + `body` (the rest, trimmed).
fn split(j: &str) -> Option<Value> {
    let mut v: Value = serde_json::from_str(j).ok()?;
    let o = v.as_object_mut()?;
    let text = o.remove("text")?.as_str().unwrap_or_default().to_owned();
    let (title, body) = text.split_once('\n').unwrap_or((&text, ""));
    o.insert("title".into(), title.trim().into());
    o.insert("body".into(), body.trim().into());
    Some(v)
}
