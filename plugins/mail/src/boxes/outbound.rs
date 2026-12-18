//! Threads the owner starts: a compose (a booking reply is one) opens a thread, or joins
//! the open one with the same recipient and normalized subject, and is kept in it as an
//! `out` message. The recipient's answer then threads by subject ([`super::thread`]).
//! Also: the product domain is seeded from config once, never over an owner's value.

use lilith_sdk::caps::{CapError, Ctx};

use super::thread::{place, Headers};
use crate::send::from::{body, Sender};

/// Seed `boxes.domain` from the configured product domain when no value is stored yet.
/// `localhost` and dotless names (no domain configured) are never seeded.
pub fn seed_domain<H>(ctx: &Ctx<'_, H>, domain: &str, now_ms: i64) -> Result<(), CapError> {
    let d = domain.trim().to_ascii_lowercase();
    if d.is_empty() || !d.contains('.') || d.ends_with(".localhost") {
        return Ok(());
    }
    ctx.execute(
        "INSERT INTO mail_settings (key, value, updated_ms) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO NOTHING",
        &[&super::DOMAIN_KEY, &d, &now_ms],
    )?;
    Ok(())
}

/// Keep outbox row `outbox_id` (sent as `sender` to `to`) in a thread; returns the thread.
/// Idempotent: a repeated compose (same outbox row) adds nothing.
pub fn keep<H>(
    ctx: &Ctx<'_, H>,
    sender: &Sender,
    outbox_id: i64,
    (to, subject, text): (&str, &str, &str),
    now_ms: i64,
) -> Result<i64, CapError> {
    let pid = format!("out:{outbox_id}");
    let known: Vec<(i64,)> = ctx.all(
        "SELECT thread_id FROM mail_messages WHERE provider_id = ?1",
        &[&pid],
    )?;
    if let Some(t) = known.first() {
        return Ok(t.0);
    }
    let to = to.trim().to_ascii_lowercase();
    let a = sender.address_id;
    let tid = place(ctx, a, &pid, &Headers::default(), subject, &to, now_ms)?;
    ctx.execute(
        "UPDATE mail_threads SET state = 'open' WHERE id = ?1 AND state = 'new'
            AND NOT EXISTS (SELECT 1 FROM mail_messages WHERE thread_id = ?1)",
        &[&tid],
    )?;
    ctx.execute(
        "INSERT INTO mail_messages (thread_id, address_id, direction, provider_id, from_addr,
            from_name, to_addr, subject, text_body, html_text, created_ms)
         VALUES (?1, ?2, 'out', ?3, ?4, ?5, ?6, ?7, ?8, '', ?9)
         ON CONFLICT (provider_id) DO NOTHING",
        &[
            &tid,
            &a,
            &pid,
            &sender.email,
            &sender.display,
            &to,
            &subject,
            &body(text, sender),
            &now_ms,
        ],
    )?;
    Ok(tid)
}
