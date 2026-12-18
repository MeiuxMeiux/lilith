//! Mailboxes: addresses on the product domain (`inbox` | `forward` | `both`, one optional
//! catch-all), inbound routing by recipient (plus-tags stripped), threads by Message-ID /
//! In-Reply-To / References then subject, and attachments typed by their bytes.
//!
//! [`receive`] runs after the legacy `mail_inbox` insert and is idempotent on Postmark's
//! `MessageID`, so a retried delivery never doubles a message or an attachment. Mail for no
//! address (and no catch-all) stays in `mail_inbox` only. Forwarding itself is a later job:
//! a `forward`/`both` delivery is marked `forward_state = 'pending'`.

pub mod addrs;
pub mod api;
pub mod attach;
pub mod b64;
pub mod ids;
pub mod outbound;
pub mod recipient;
pub(crate) mod route;
pub mod scope;
pub mod thread;
pub mod view;

use lilith_sdk::caps::{CapError, Ctx};
use serde_json::Value;

use crate::hooks::inbound::{clip, one_line};

/// Settings key: the product domain; recipients on other domains never route.
pub const DOMAIN_KEY: &str = "boxes.domain";
const FIELD_CAP: usize = 998;

/// What [`receive`] did with one delivery.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Routed {
    /// No address and no catch-all: kept in `mail_inbox` only.
    Unrouted,
    Stored {
        message: i64,
        thread: i64,
    },
}

/// Route, thread and store one Postmark inbound payload (`text`/`html_text` already cut).
pub fn receive<H>(
    ctx: &Ctx<'_, H>,
    v: &Value,
    inbox_id: Option<i64>,
    body: (&str, &str),
    now_ms: i64,
) -> Result<Routed, CapError> {
    let pid = clip(v["MessageID"].as_str().unwrap_or_default(), FIELD_CAP);
    let known: Vec<(i64, i64)> = ctx.all(
        "SELECT id, thread_id FROM mail_messages WHERE provider_id = ?1",
        &[&pid],
    )?;
    let (message, thread) = match known.first() {
        Some(&(m, t)) => (m, t),
        None => {
            let Some(hit) = recipient::route(ctx, v)? else {
                return Ok(Routed::Unrouted);
            };
            let f = |k: &str| clip(&one_line(v[k].as_str().unwrap_or_default()), FIELD_CAP);
            let from = sender(v);
            let subject = f("Subject");
            let hdr = thread::Headers::of(v);
            let tid = thread::place(ctx, hit.address, &pid, &hdr, &subject, &from, now_ms)?;
            let forward = if hit.mode == "inbox" || looped(v) {
                "none"
            } else {
                "pending"
            };
            ctx.execute(
                "INSERT INTO mail_messages (thread_id, address_id, inbox_id, direction,
                    provider_id, message_id, in_reply_to, refs, from_addr, from_name, to_addr,
                    cc_addr, plus_tag, subject, text_body, html_text, spam_score,
                    forward_state, created_ms)
                 VALUES (?1, ?2, ?3, 'in', ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14,
                    ?15, ?16, ?17, ?18) ON CONFLICT (provider_id) DO NOTHING",
                &[
                    &tid,
                    &hit.address,
                    &inbox_id,
                    &pid,
                    &hdr.message_id,
                    &hdr.in_reply_to,
                    &hdr.refs,
                    &from,
                    &f("FromName"),
                    &f("To"),
                    &f("Cc"),
                    &hit.tag,
                    &subject,
                    &body.0,
                    &body.1,
                    &v["SpamScore"].as_f64(),
                    &forward,
                    &now_ms,
                ],
            )?;
            let mid: Vec<(i64,)> = ctx.all(
                "SELECT id FROM mail_messages WHERE provider_id = ?1",
                &[&pid],
            )?;
            let mid = mid
                .first()
                .map(|r| r.0)
                .ok_or(CapError::Backend("lost row".into()))?;
            (mid, tid)
        }
    };
    attach::store_all(ctx, message, v, now_ms)?;
    Ok(Routed::Stored { message, thread })
}

/// Loop guard: our own forwards carry `X-Lilith-Forward` and are never forwarded again.
fn looped(v: &Value) -> bool {
    let mark = crate::send::headers::FORWARD_MARK;
    v["Headers"].as_array().into_iter().flatten().any(|h| {
        h["Name"]
            .as_str()
            .is_some_and(|n| n.eq_ignore_ascii_case(mark))
    })
}

/// The sender's bare address, lowercased (FromFull first, then the From header).
pub fn sender(v: &Value) -> String {
    let full = v["FromFull"]["Email"].as_str().unwrap_or_default();
    let raw = if full.trim().is_empty() {
        let f = v["From"].as_str().unwrap_or_default();
        match (f.rfind('<'), f.rfind('>')) {
            (Some(a), Some(b)) if a < b => &f[a + 1..b],
            _ => f,
        }
    } else {
        full
    };
    clip(&one_line(raw.trim()), FIELD_CAP).to_ascii_lowercase()
}
