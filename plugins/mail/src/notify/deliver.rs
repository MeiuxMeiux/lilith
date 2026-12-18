//! Notify-all: one notice to many recipients. Each recipient's switch is read live;
//! wanted -> one transactional outbox row, else a skipped log row. The idempotency key
//! is `notify:<kind>:<ref>:<user>`, so re-running an event (retry, restart) sends nothing new.

use lilith_sdk::caps::{CapError, Ctx};

use super::{log, prefs, Kind, Role};
use crate::lists::Sealer;
use crate::send::{enqueue, Message, Stream};

/// One notice: what happened (`kind` + `reference`, e.g. a booking or run id) and its copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub kind: Kind,
    pub reference: String,
    pub subject: String,
    pub text: String,
    pub html: Option<String>,
}

/// A person to notify. The address is used for this call only (the outbox seals it).
#[derive(Clone, PartialEq, Eq)]
pub struct Recipient {
    pub user: String,
    pub role: Role,
    pub email: String,
    /// One of this person's bookings is affected by the notice's event.
    pub affected: bool,
}

impl std::fmt::Debug for Recipient {
    // The address is never printed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recipient")
            .field("user", &self.user)
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

/// What a notify call did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tally {
    pub queued: usize,
    /// Switched off by the recipient (or by the role default).
    pub off: usize,
    /// Already decided earlier (same key).
    pub repeat: usize,
}

/// The idempotency key for (notice, user).
pub fn key(kind: Kind, reference: &str, user: &str) -> String {
    format!("notify:{}:{reference}:{user}", kind.as_str())
}

/// Queue `n` once per recipient who wants it; `from` is the sending address.
pub fn notify_all<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    from: &str,
    n: &Notice,
    to: &[Recipient],
    now_ms: i64,
) -> Result<Tally, CapError> {
    let mut t = Tally::default();
    for r in to {
        let k = key(n.kind, &n.reference, &r.user);
        if log::seen(ctx, &k)? {
            t.repeat += 1;
            continue;
        }
        if !prefs::wants(ctx, (&r.user, r.role), n.kind, r.affected)? {
            log::record(ctx, &k, (n.kind, &r.user), None, Some(log::OFF), now_ms)?;
            t.off += 1;
            continue;
        }
        let m = Message {
            idem_key: k.clone(),
            stream: Stream::Transactional,
            to: r.email.clone(),
            from: from.into(),
            subject: n.subject.clone(),
            text: n.text.clone(),
            html: n.html.clone(),
            headers: Vec::new(),
            unsub: None,
        };
        let q = enqueue(ctx, s, &m, now_ms)?;
        log::record(ctx, &k, (n.kind, &r.user), Some(q.id), None, now_ms)?;
        if q.created {
            t.queued += 1;
        } else {
            t.repeat += 1;
        }
    }
    Ok(t)
}
