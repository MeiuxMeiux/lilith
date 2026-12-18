//! The outbox: one row per message, unique idempotency key, never deleted. Rows move
//! queued -> sending -> sent | failed, or to refused (retryable later); sent is final.

use lilith_store::Conn;

use crate::error::{Result, SmsError};
use crate::optout;
use crate::seal::{self, Sealer};

/// Longest body accepted (ten concatenated segments).
pub const MAX_BODY: usize = 1600;

/// A message to send. `idem_key` makes it idempotent: the same key sends once.
#[derive(Clone, PartialEq, Eq)]
pub struct Outgoing {
    pub idem_key: String,
    pub to: String,
    /// Resource purpose: the provider acts on `lilith:<instance>:<purpose>` only.
    pub purpose: String,
    pub body: String,
}

impl std::fmt::Debug for Outgoing {
    // The number and body are never printed.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Outgoing")
            .field("idem_key", &self.idem_key)
            .field("purpose", &self.purpose)
            .finish_non_exhaustive()
    }
}

/// A sent message. `duplicate`: the key had already been sent; nothing new went out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    pub id: i64,
    pub provider_id: String,
    pub duplicate: bool,
}

impl Outgoing {
    pub(crate) fn validate(&self) -> Result<()> {
        optout::e164(&self.to)?;
        crate::label("x", &self.purpose)?;
        let ok_key = (1..=128).contains(&self.idem_key.len());
        let ok_body = !self.body.trim().is_empty() && self.body.chars().count() <= MAX_BODY;
        if !ok_key || !ok_body {
            return Err(SmsError::Invalid("idem_key or body".into()));
        }
        Ok(())
    }
}

/// Insert (idempotent) and return (id, status, provider_id). The number is stored only
/// sealed + indexed in `sms_outbox_to`; `to_number` stays '' (a trigger refuses others).
pub(crate) fn upsert(
    t: &Conn<'_>,
    s: &dyn Sealer,
    m: &Outgoing,
    now: i64,
) -> Result<(i64, String, Option<String>)> {
    seal::sync(t, s, now)?;
    t.execute(
        "INSERT INTO sms_outbox (idem_key, to_number, purpose, body, status, created_ms, updated_ms)
         VALUES (?1, '', ?2, ?3, 'queued', ?4, ?4) ON CONFLICT (idem_key) DO NOTHING",
        (&m.idem_key, &m.purpose, &m.body, now),
    )?;
    let row: (i64, String, Option<String>) = t.one(
        "SELECT id, status, provider_id FROM sms_outbox WHERE idem_key = ?1",
        [&m.idem_key],
    )?;
    seal::insert_to(t, s, row.0, &m.to)?;
    Ok(row)
}

/// Claim a row for sending (counts toward the day cap from now on). False if another
/// caller holds it or it is already sent.
pub(crate) fn claim(t: &Conn<'_>, id: i64, day: i64, now: i64) -> lilith_store::Result<bool> {
    let n = t.execute(
        "UPDATE sms_outbox SET status = 'sending', reason = NULL, day = ?2, updated_ms = ?3
         WHERE id = ?1 AND status IN ('queued', 'refused', 'failed')",
        (id, day, now),
    )?;
    Ok(n == 1)
}

/// Messages sent or in flight on local day `day`.
pub(crate) fn used(t: &Conn<'_>, day: i64) -> lilith_store::Result<i64> {
    let (n,): (i64,) = t.one(
        "SELECT COUNT(*) FROM sms_outbox WHERE day = ?1 AND status IN ('sending', 'sent')",
        [day],
    )?;
    Ok(n)
}

/// Final status for a row (never from sent: the trigger refuses).
pub(crate) fn mark(
    t: &Conn<'_>,
    id: i64,
    status: &str,
    detail: Option<&str>,
    now: i64,
) -> lilith_store::Result<()> {
    let (provider, reason) = if status == "sent" {
        (detail, None)
    } else {
        (None, detail)
    };
    t.execute(
        "UPDATE sms_outbox SET status = ?2, provider_id = COALESCE(?3, provider_id),
            reason = ?4, updated_ms = ?5 WHERE id = ?1",
        (id, status, provider, reason, now),
    )?;
    Ok(())
}

/// (status, reason) of a message by key, for hosts and tests.
pub fn status(t: &Conn<'_>, idem_key: &str) -> Result<Option<(String, Option<String>)>> {
    Ok(t.opt(
        "SELECT status, reason FROM sms_outbox WHERE idem_key = ?1",
        [idem_key],
    )?)
}
