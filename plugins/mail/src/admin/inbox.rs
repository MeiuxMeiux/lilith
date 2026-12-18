//! Inbox (stored text only, M8-02) and recent outbox rows, addresses masked by default.

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::{json, Value};

use super::reply::mask;
use super::{Admin, Reply};
use crate::addr;

/// Rows per page.
pub const PAGE: i64 = 50;

/// Mask (or keep) the `from`/`to` fields of one inbox row built by SQL `json_object`.
fn row(json: &str, full: bool) -> Result<Value, CapError> {
    let mut v: Value = serde_json::from_str(json).map_err(|e| CapError::Backend(e.to_string()))?;
    for k in ["from", "to"] {
        let a = v[k].as_str().unwrap_or_default();
        v[k] = if full { a.into() } else { mask(a).into() };
    }
    Ok(v)
}

/// Per-address read scope as SQL: parameter `?n` is `,id,id,` (integer address ids the
/// caller may read; `json_each` is outside the plugin wall), or NULL for every address. A scoped caller sees only rows routed to
/// one of its addresses; a row routed nowhere stays hidden from it (fail closed).
fn in_scope(n: u8) -> String {
    format!(
        "(?{n} IS NULL OR id IN (SELECT m.inbox_id FROM mail_messages m
         WHERE instr(?{n}, ',' || m.address_id || ',') > 0))"
    )
}

fn scope_list(scope: Option<&[i64]>) -> Option<String> {
    scope.map(|a| a.iter().fold(",".to_string(), |s, id| format!("{s}{id},")))
}

/// Newest first; `before` is the id cursor of the previous page. `scope` from
/// [`crate::boxes::scope::addresses`] (None = every address).
pub fn list<H>(
    ctx: &Ctx<'_, H>,
    before: Option<i64>,
    (full, scope): (bool, Option<&[i64]>),
) -> Result<Reply, CapError> {
    let cursor = before.unwrap_or(i64::MAX);
    let sql = format!(
        "SELECT id, json_object('id', id, 'from', from_addr, 'to', to_addr,
            'subject', subject, 'received_ms', received_ms)
         FROM mail_inbox WHERE id < ?1 AND {} ORDER BY id DESC LIMIT ?2",
        in_scope(3)
    );
    let rows: Vec<(i64, String)> = ctx.all(&sql, &[&cursor, &PAGE, &scope_list(scope)])?;
    let items = rows
        .iter()
        .map(|r| row(&r.1, full))
        .collect::<Result<Vec<_>, _>>()?;
    let next = rows
        .last()
        .map(|r| r.0)
        .filter(|_| rows.len() as i64 == PAGE);
    Ok(Reply::ok(json!({ "items": items, "next_before": next })))
}

/// One message: plain text and the server-side text of its HTML part (never raw HTML).
/// Out of scope answers the same 404 as a missing row.
pub fn read<H>(
    ctx: &Ctx<'_, H>,
    id: i64,
    (full, scope): (bool, Option<&[i64]>),
) -> Result<Reply, CapError> {
    let sql = format!(
        "SELECT json_object('id', id, 'from', from_addr, 'to', to_addr, 'subject', subject,
            'text', text_body, 'html_text', html_text, 'received_ms', received_ms)
         FROM mail_inbox WHERE id = ?1 AND {}",
        in_scope(2)
    );
    let rows: Vec<(String,)> = ctx.all(&sql, &[&id, &scope_list(scope)])?;
    match rows.first() {
        Some(r) => Ok(Reply::ok(row(&r.0, full)?)),
        None => Ok(Reply::not_found()),
    }
}

/// Recent outbox rows. The recipient is sealed at rest: without the address permission
/// it is never opened; with it, it is opened only to build this response.
pub fn outbox<H>(admin: &Admin<'_>, ctx: &Ctx<'_, H>, full: bool) -> Result<Reply, CapError> {
    let rows: Vec<(String, Option<Vec<u8>>)> = ctx.all(
        "SELECT json_object('id', id, 'stream', stream, 'status', status, 'subject', subject,
            'last_error', last_error, 'created_ms', created_ms), to_sealed
         FROM mail_outbox ORDER BY id DESC LIMIT ?1",
        &[&PAGE],
    )?;
    let mut items = Vec::with_capacity(rows.len());
    for (j, sealed) in rows {
        let mut v: Value =
            serde_json::from_str(&j).map_err(|e| CapError::Backend(e.to_string()))?;
        v["to"] = match (&sealed, full) {
            (Some(ct), true) => addr::open(admin.sealer, ct)?.as_str().into(),
            _ => "***".into(),
        };
        items.push(v);
    }
    Ok(Reply::ok(json!({ "items": items })))
}
