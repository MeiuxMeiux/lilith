//! Read-only support export (`lilith export support`): one JSON object per roadmap item
//! with its live vote count, built by SQLite's `json_object` so the CLI can include this
//! file without the plugin's web stack. Member ids, request bodies and voters never leave.
//! `created` is the request's filing time (null for card items). Times are unix ms (UTC).

use lilith_store::{Conn, Result};
use serde_json::Value;

/// The table this export reads; absent = the plugin is off on this site.
pub const TABLE: &str = "roadmap_items";

const SQL: &str = "SELECT json_object(
    'id', i.id, 'source', i.source, 'title', i.title, 'status', i.status,
    'visibility', i.visibility, 'updated', i.updated_at,
    'created', (SELECT r.created_at FROM roadmap_requests r
        WHERE i.source = 'request' AND r.id = i.source_key),
    'votes', (SELECT COUNT(*) FROM roadmap_votes v WHERE v.item_id = i.id))
  FROM roadmap_items i WHERE i.updated_at >= ?1 ORDER BY i.updated_at, i.id";

/// Items touched at or after `since_ms` (0 = all), oldest first.
pub fn rows(c: &Conn<'_>, since_ms: i64) -> Result<Vec<Value>> {
    let raw: Vec<(String,)> = c.all(SQL, [since_ms])?;
    Ok(raw
        .into_iter()
        .filter_map(|(j,)| serde_json::from_str(&j).ok())
        .collect())
}
