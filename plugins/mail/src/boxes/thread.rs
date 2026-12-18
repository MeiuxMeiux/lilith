//! Threading: a delivery joins the thread of any message it answers (In-Reply-To, then
//! References, newest first, same address), else a thread with the same sender and
//! normalized subject active in the last 90 days, else a new thread. A reply reopens a
//! `done` thread; a `spam` thread stays spam.

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::Value;

use super::ids::{msg_ids, norm_subject};
use crate::hooks::inbound::clip;

/// How far back subject threading looks.
pub const SUBJECT_WINDOW_MS: i64 = 90 * 24 * 3600 * 1000;
/// At most this many referenced ids are matched (the newest).
const MAX_IDS: usize = 50;
const HDR_CAP: usize = 8 * 1024;

/// The threading headers of one delivery.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Headers {
    pub message_id: String,
    pub in_reply_to: String,
    pub refs: String,
}

impl Headers {
    /// Read from Postmark's `Headers` array (names case-insensitive); `MessageID` is not it.
    pub fn of(v: &Value) -> Self {
        let mut h = Self::default();
        for e in v["Headers"].as_array().into_iter().flatten() {
            let name = e["Name"].as_str().unwrap_or_default().to_ascii_lowercase();
            let val = clip(e["Value"].as_str().unwrap_or_default().trim(), HDR_CAP);
            match name.as_str() {
                "message-id" => h.message_id = val,
                "in-reply-to" => h.in_reply_to = val,
                "references" => h.refs = val,
                _ => {}
            }
        }
        h
    }

    /// Ids this message answers: In-Reply-To first, then References newest first.
    pub fn answers(&self) -> Vec<String> {
        let mut ids = msg_ids(&self.in_reply_to);
        let mut refs = msg_ids(&self.refs);
        refs.reverse();
        ids.extend(refs);
        ids.truncate(MAX_IDS);
        ids
    }
}

/// The thread for this delivery (existing or new); `origin` is its provider id.
pub fn place<H>(
    ctx: &Ctx<'_, H>,
    address: i64,
    origin: &str,
    h: &Headers,
    subject: &str,
    from: &str,
    now_ms: i64,
) -> Result<i64, CapError> {
    let norm = norm_subject(subject);
    let found = find(ctx, address, &h.answers(), &norm, from, now_ms)?;
    if let Some(id) = found {
        ctx.execute(
            "UPDATE mail_threads SET last_ms = max(last_ms, ?1),
                state = CASE WHEN state = 'done' THEN 'open' ELSE state END WHERE id = ?2",
            &[&now_ms, &id],
        )?;
        return Ok(id);
    }
    ctx.execute(
        "INSERT INTO mail_threads (address_id, origin, subject, subject_norm, counterpart,
            last_ms, created_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)
         ON CONFLICT (origin) DO NOTHING",
        &[&address, &origin, &subject, &norm, &from, &now_ms],
    )?;
    let r: Vec<(i64,)> = ctx.all("SELECT id FROM mail_threads WHERE origin = ?1", &[&origin])?;
    r.first()
        .map(|r| r.0)
        .ok_or(CapError::Backend("lost thread".into()))
}

fn find<H>(
    ctx: &Ctx<'_, H>,
    address: i64,
    ids: &[String],
    norm: &str,
    from: &str,
    now_ms: i64,
) -> Result<Option<i64>, CapError> {
    for id in ids {
        let r: Vec<(i64,)> = ctx.all(
            "SELECT thread_id FROM mail_messages WHERE address_id = ?1 AND message_id = ?2
             ORDER BY id DESC LIMIT 1",
            &[&address, id],
        )?;
        if let Some(t) = r.first() {
            return Ok(Some(t.0));
        }
    }
    if norm.is_empty() || from.is_empty() {
        return Ok(None);
    }
    let r: Vec<(i64,)> = ctx.all(
        "SELECT id FROM mail_threads WHERE address_id = ?1 AND counterpart = ?2
            AND subject_norm = ?3 AND last_ms >= ?4 ORDER BY last_ms DESC LIMIT 1",
        &[&address, &from, &norm, &(now_ms - SUBJECT_WINDOW_MS)],
    )?;
    Ok(r.first().map(|t| t.0))
}
