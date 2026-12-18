//! Threads admin: a page of threads (newest first, optional address filter) and one
//! thread with its messages, outbox status for out messages and attachment metadata.
//! Read scope ([`super::scope::READ`]) is applied in SQL; out of scope reads as 404.
//! Counterpart addresses are masked unless the caller holds `mail.read_addresses`.

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::{json, Value};

use crate::admin::{mask, Reply};

/// Threads per page.
pub const PAGE: i64 = 50;

pub(crate) fn parse(j: &str) -> Result<Value, CapError> {
    serde_json::from_str(j).map_err(|e| CapError::Backend(e.to_string()))
}

/// Is `address` inside the read scope (None = every address)?
pub(crate) fn scoped(read: Option<&[i64]>, address: i64) -> bool {
    read.is_none_or(|a| a.contains(&address))
}

/// Scope as an SQL parameter: `,id,id,` or NULL (see `admin::inbox`).
fn list(read: Option<&[i64]>) -> Option<String> {
    read.map(|a| a.iter().fold(",".to_string(), |s, id| format!("{s}{id},")))
}

fn hide(v: &mut Value, k: &str, full: bool) {
    if !full {
        v[k] = mask(v[k].as_str().unwrap_or_default()).into();
    }
}

/// One page; `before` is the id cursor of the previous page.
pub fn threads<H>(
    ctx: &Ctx<'_, H>,
    read: Option<&[i64]>,
    (address, before): (Option<i64>, Option<i64>),
    full: bool,
) -> Result<Reply, CapError> {
    let rows: Vec<(i64, String)> = ctx.all(
        "SELECT t.id, json_object('id', t.id, 'address_id', t.address_id, 'subject', t.subject,
            'counterpart', t.counterpart, 'state', t.state, 'unread', t.state = 'new',
            'count', (SELECT COUNT(*) FROM mail_messages m WHERE m.thread_id = t.id),
            'last_ms', t.last_ms)
         FROM mail_threads t WHERE t.id < ?1 AND (?2 IS NULL OR t.address_id = ?2)
            AND (?3 IS NULL OR instr(?3, ',' || t.address_id || ',') > 0)
         ORDER BY t.id DESC LIMIT ?4",
        &[&before.unwrap_or(i64::MAX), &address, &list(read), &PAGE],
    )?;
    let mut items = Vec::new();
    for (_, j) in &rows {
        let mut v = parse(j)?;
        hide(&mut v, "counterpart", full);
        items.push(v);
    }
    let next = rows
        .last()
        .map(|r| r.0)
        .filter(|_| rows.len() as i64 == PAGE);
    Ok(Reply::ok(json!({ "items": items, "next_before": next })))
}

/// The address of thread `id` when it exists and is in scope.
pub fn visible<H>(ctx: &Ctx<'_, H>, read: Option<&[i64]>, id: i64) -> Result<bool, CapError> {
    let r: Vec<(i64,)> = ctx.all("SELECT address_id FROM mail_threads WHERE id = ?1", &[&id])?;
    Ok(r.first().is_some_and(|r| scoped(read, r.0)))
}

/// One thread, oldest message first. Opening a new thread marks it `open`.
pub fn thread<H>(
    ctx: &Ctx<'_, H>,
    read: Option<&[i64]>,
    id: i64,
    full: bool,
) -> Result<Reply, CapError> {
    if !visible(ctx, read, id)? {
        return Ok(Reply::not_found());
    }
    let t: Vec<(String,)> = ctx.all(
        "SELECT json_object('id', id, 'address_id', address_id, 'subject', subject,
            'counterpart', counterpart, 'state', state) FROM mail_threads WHERE id = ?1",
        &[&id],
    )?;
    let mut out = parse(&t.first().map(|r| r.0.clone()).unwrap_or_default())?;
    hide(&mut out, "counterpart", full);
    let msgs: Vec<(i64, String)> = ctx.all(
        "SELECT m.id, json_object('id', m.id, 'direction', m.direction, 'from', m.from_addr,
            'to', m.to_addr, 'subject', m.subject,
            'text', CASE WHEN m.text_body = '' THEN m.html_text ELSE m.text_body END,
            'html', '', 'at_ms', m.created_ms, 'status', o.status, 'reason', o.last_error)
         FROM mail_messages m LEFT JOIN mail_outbox o ON m.provider_id = 'out:' || o.id
         WHERE m.thread_id = ?1 ORDER BY m.id",
        &[&id],
    )?;
    let att: Vec<(i64, String)> = ctx.all(
        "SELECT message_id, json_object('id', id, 'name', name, 'content_type', content_type,
            'size', size, 'refused', refused IS NOT NULL)
         FROM mail_attachments WHERE message_id IN
            (SELECT id FROM mail_messages WHERE thread_id = ?1) ORDER BY message_id, idx",
        &[&id],
    )?;
    let mut messages = Vec::new();
    for (mid, j) in &msgs {
        let mut v = parse(j)?;
        let side = if v["direction"] == "in" { "from" } else { "to" };
        hide(&mut v, side, full);
        let a = att.iter().filter(|a| a.0 == *mid).map(|a| parse(&a.1));
        let mut a = a.collect::<Result<Vec<_>, _>>()?;
        a.iter_mut()
            .for_each(|x| x["refused"] = (x["refused"] == 1).into());
        v["attachments"] = a.into();
        messages.push(v);
    }
    out["messages"] = messages.into();
    ctx.execute(
        "UPDATE mail_threads SET state = 'open' WHERE id = ?1 AND state = 'new'",
        &[&id],
    )?;
    Ok(Reply::ok(out))
}
