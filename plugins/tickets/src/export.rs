//! Read-only support export (`lilith export support`): one JSON object per visible ticket,
//! built by SQLite's `json_object`, so the CLI can include this file without the plugin's
//! web stack. No reporter, page URL, user agent, body, comment text or screenshot ever
//! leaves: only counts and times. Hidden tickets (spam) stay out. `first_staff_reply` is
//! the first comment the reporter can see that someone else wrote (internal notes are not
//! replies); `closed` is the last move into resolved/wontfix while the ticket stays closed.
//! Times are unix milliseconds (UTC).

use lilith_store::{Conn, Result};
use serde_json::Value;

/// The table this export reads; absent = the plugin is off on this site.
pub const TABLE: &str = "tickets_tickets";

const SQL: &str = "SELECT json_object(
    'id', t.id, 'number', t.number, 'kind', t.kind, 'status', t.status, 'title', t.title,
    'created', t.created_at, 'updated', t.updated_at,
    'first_staff_reply', (SELECT MIN(c.created_at) FROM tickets_comments c
        WHERE c.ticket_id = t.id AND c.internal = 0
          AND NOT (t.reporter_kind = 'user' AND c.author = t.reporter)),
    'closed', CASE WHEN t.status IN ('resolved', 'wontfix') THEN
        (SELECT MAX(e.at) FROM tickets_events e WHERE e.ticket_id = t.id AND e.kind = 'status'
           AND (e.detail LIKE '%->resolved' OR e.detail LIKE '%->wontfix')) END,
    'has_pin', json(CASE WHEN EXISTS (SELECT 1 FROM tickets_anchors a WHERE a.ticket_id = t.id)
        THEN 'true' ELSE 'false' END))
  FROM tickets_tickets t WHERE t.hidden = 0 AND t.updated_at >= ?1 ORDER BY t.number";

/// Tickets touched at or after `since_ms` (0 = all), oldest number first.
pub fn rows(c: &Conn<'_>, since_ms: i64) -> Result<Vec<Value>> {
    let raw: Vec<(String,)> = c.all(SQL, [since_ms])?;
    Ok(raw
        .into_iter()
        .filter_map(|(j,)| serde_json::from_str(&j).ok())
        .collect())
}
