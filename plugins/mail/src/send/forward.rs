//! Forwarding (`forward` / `both` addresses). A target must verify by link before
//! anything goes to it, and while test mode is on only an allowlisted target can verify.
//! A forward is a NEW message from the address (`"<sender> via <display>" <address>`),
//! Reply-To the original sender, original headers quoted in the body: the outside sender
//! is never spoofed. Loop guard: inbound mail carrying [`FORWARD_MARK`] is never marked
//! pending (boxes), mail from our own domain is skipped, and a thread forwards at most
//! [`HOURLY_CAP`] messages an hour. Each (message, target) is decided once (`mail_forward_log`).
//! Targets are added and verified in [`super::verify`].

use lilith_sdk::caps::{CapError, Ctx};

use super::from::{self, named};
use super::headers::FORWARD_MARK;
use super::outbox::{enqueue, Message};
use super::Stream;
use crate::lists::Sealer;

/// Forwards one thread may send per rolling hour (per target).
pub const HOURLY_CAP: i64 = 5;

/// What one forwarding pass did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Forwarded {
    pub queued: usize,
    pub skipped: usize,
}

/// Queue a forward for every pending message and verified, active target not yet decided.
pub fn run<H>(ctx: &Ctx<'_, H>, s: &dyn Sealer, now_ms: i64) -> Result<Forwarded, CapError> {
    let own = from::domain(ctx)?.map(|d| format!("@{d}"));
    let due: Vec<(i64, i64, i64, String)> = ctx.all(
        "SELECT m.id, f.id, m.thread_id, f.target FROM mail_messages m
         JOIN mail_forwards f ON f.address_id = m.address_id
            AND f.verified_ms IS NOT NULL AND f.active = 1
         WHERE m.forward_state = 'pending' AND m.direction = 'in'
            AND NOT EXISTS (SELECT 1 FROM mail_forward_log l
                WHERE l.message_id = m.id AND l.forward_id = f.id)
         ORDER BY m.id, f.id LIMIT 100",
        &[],
    )?;
    let mut out = Forwarded::default();
    for (mid, fid, tid, target) in due {
        let sent: Vec<(i64,)> = ctx.all(
            "SELECT COUNT(*) FROM mail_forward_log WHERE thread_id = ?1 AND forward_id = ?2
                AND outbox_id IS NOT NULL AND created_ms > ?3",
            &[&tid, &fid, &(now_ms - 3_600_000)],
        )?;
        let m = message(ctx, mid, (fid, &target))?;
        let skip = match &m {
            None => Some("address has no sender"),
            Some((_, sender)) if own.as_ref().is_some_and(|d| sender.ends_with(d.as_str())) => {
                Some("loop: sender is on our domain")
            }
            Some(_) if sent.first().map_or(0, |r| r.0) >= HOURLY_CAP => Some("hourly cap"),
            Some(_) => None,
        };
        let outbox = match (skip, m) {
            (None, Some((m, _))) => Some(enqueue(ctx, s, &m, now_ms)?.id),
            _ => None,
        };
        ctx.execute(
            "INSERT INTO mail_forward_log (message_id, forward_id, thread_id, outbox_id, skipped,
                created_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT DO NOTHING",
            &[&mid, &fid, &tid, &outbox, &skip, &now_ms],
        )?;
        match outbox {
            Some(_) => out.queued += 1,
            None => out.skipped += 1,
        }
    }
    Ok(out)
}

/// The forward of message `mid` to `target`, plus the original sender's address.
fn message<H>(
    ctx: &Ctx<'_, H>,
    mid: i64,
    (fid, target): (i64, &str),
) -> Result<Option<(Message, String)>, CapError> {
    let a: Vec<(String, String, String, String)> = ctx.all(
        "SELECT from_addr, from_name, to_addr, subject FROM mail_messages WHERE id = ?1",
        &[&mid],
    )?;
    let b: Vec<(String, i64)> = ctx.all(
        "SELECT text_body, address_id FROM mail_messages WHERE id = ?1",
        &[&mid],
    )?;
    let (Some((sender, name, to, subject)), Some((text, addr))) =
        (a.into_iter().next(), b.into_iter().next())
    else {
        return Ok(None);
    };
    let Some(box_) = from::of(ctx, addr)? else {
        return Ok(None);
    };
    let who = if name.trim().is_empty() {
        &sender
    } else {
        &name
    };
    let original = named(&name, &sender);
    let m = Message {
        idem_key: format!("fwd:{mid}:{fid}"),
        stream: Stream::Transactional,
        to: target.to_string(),
        from: named(&format!("{who} via {}", box_.display), &box_.email),
        subject,
        text: format!(
            "---------- Forwarded message ----------\nFrom: {original}\nTo: {to}\n\n{text}"
        ),
        html: None,
        headers: vec![
            ("Reply-To".into(), original),
            (FORWARD_MARK.into(), box_.email.clone()),
        ],
        unsub: None,
    };
    Ok(Some((m, sender)))
}
