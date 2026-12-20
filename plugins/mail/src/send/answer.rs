//! Reply-from and compose: mail goes out from a held address (its display name and
//! signature), scoped by `mail.reply` per address. A reply answers the thread's newest
//! inbound message with `In-Reply-To` + `References`, so it threads in the other client
//! (a thread the owner started answers its recipient), and is kept as an `out` message.

use lilith_sdk::caps::{CapError, Ctx};

use super::from::{self, body, re, references};
use super::outbox::{insert, Enqueued, Message};
use super::{testmode, Status, Stream};
use crate::boxes::scope;
use crate::lists::Sealer;

/// Why a reply or compose was refused (nothing queued).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The caller's `mail.reply` grants do not name this address.
    Scope,
    /// Unknown thread, or it has no message to answer.
    NotFound,
    /// The address is inactive or the product domain is not set.
    NoSender,
    /// Recipient, subject or text missing or malformed.
    BadInput,
}

/// What to send: `(idem_key, text)`; compose adds `(to, subject)`.
pub type Outcome = Result<Result<Enqueued, Refused>, CapError>;

/// Reply in thread `thread` as the thread's address.
pub fn reply<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    (principal, thread): (&str, i64),
    (idem, text): (&str, &str),
    now_ms: i64,
) -> Outcome {
    if text.trim().is_empty() || idem.is_empty() {
        return Ok(Err(Refused::BadInput));
    }
    let rows: Vec<(i64, i64, String, String)> = ctx.all(
        "SELECT id, address_id, CASE direction WHEN 'in' THEN from_addr ELSE to_addr END,
            message_id FROM mail_messages
         WHERE thread_id = ?1 ORDER BY direction = 'in' DESC, id DESC LIMIT 1",
        &[&thread],
    )?;
    let Some((mid, address, to, parent)) = rows.into_iter().next() else {
        return Ok(Err(Refused::NotFound));
    };
    let rest: Vec<(String, String)> = ctx.all(
        "SELECT refs, subject FROM mail_messages WHERE id = ?1",
        &[&mid],
    )?;
    let (refs, subject) = rest.into_iter().next().unwrap_or_default();
    if !scope::allows(ctx, principal, scope::REPLY, address)? {
        return Ok(Err(Refused::Scope));
    }
    let Some(sender) = from::of(ctx, address)? else {
        return Ok(Err(Refused::NoSender));
    };
    let refs = references(&refs, &parent);
    let mut headers = Vec::new();
    if !parent.is_empty() {
        headers.push(("In-Reply-To".to_string(), parent.clone()));
    }
    if !refs.is_empty() {
        headers.push(("References".to_string(), refs.clone()));
    }
    let m = Message {
        idem_key: format!("reply:{idem}"),
        stream: Stream::Transactional,
        to: to.clone(),
        from: sender.header(),
        subject: re(&subject),
        text: body(text, &sender),
        html: None,
        headers,
        unsub: None,
    };
    let q = door(ctx, s, &m, now_ms)?;
    ctx.execute(
        "INSERT INTO mail_messages (thread_id, address_id, direction, provider_id, in_reply_to,
            refs, from_addr, from_name, to_addr, subject, text_body, html_text, created_ms)
         VALUES (?1, ?2, 'out', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, '', ?11)
         ON CONFLICT (provider_id) DO NOTHING",
        &[
            &thread,
            &address,
            &format!("out:{}", q.id),
            &parent,
            &refs,
            &sender.email,
            &sender.display,
            &to,
            &m.subject,
            &m.text,
            &now_ms,
        ],
    )?;
    ctx.execute(
        "UPDATE mail_threads SET last_ms = MAX(last_ms, ?2) WHERE id = ?1",
        &[&thread, &now_ms],
    )?;
    Ok(Ok(q))
}

/// New mail from `address` (with its signature) to `to`.
pub fn compose<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    (principal, address): (&str, i64),
    (to, subject): (&str, &str),
    (idem, text): (&str, &str),
    now_ms: i64,
) -> Outcome {
    let bad = subject.trim().is_empty() || subject.chars().any(char::is_control);
    if bad || text.trim().is_empty() || idem.is_empty() || !testmode::plain(to.trim()) {
        return Ok(Err(Refused::BadInput));
    }
    if !scope::allows(ctx, principal, scope::REPLY, address)? {
        return Ok(Err(Refused::Scope));
    }
    let Some(sender) = from::of(ctx, address)? else {
        return Ok(Err(Refused::NoSender));
    };
    let m = Message {
        idem_key: format!("compose:{idem}"),
        stream: Stream::Transactional,
        to: to.trim().to_string(),
        from: sender.header(),
        subject: subject.to_string(),
        text: body(text, &sender),
        html: None,
        headers: Vec::new(),
        unsub: None,
    };
    Ok(Ok(door(ctx, s, &m, now_ms)?))
}

/// Queue `m`, or park it `held` at once when test mode holds its recipient, so the staff
/// reply already says held (the drain still re-checks live for rows queued earlier).
fn door<H>(ctx: &Ctx<'_, H>, s: &dyn Sealer, m: &Message, now: i64) -> Result<Enqueued, CapError> {
    let start = match testmode::state(ctx)?.holds(&m.to) {
        true => (Status::Held, Some(testmode::HELD)),
        false => (Status::Queued, None),
    };
    insert(ctx, s, m, start, now)
}
