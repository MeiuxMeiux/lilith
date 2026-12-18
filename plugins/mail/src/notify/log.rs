//! `mail_notify_log`: one append-only row per notification decision, keyed like the
//! outbox row it produced (or would have). A key already present means "decided": the
//! jobs check it first, so a restart never sends or re-decides twice.

use lilith_sdk::caps::{CapError, Ctx};

use super::Kind;

/// True when `key` was already decided (sent or skipped).
pub fn seen<H>(ctx: &Ctx<'_, H>, key: &str) -> Result<bool, CapError> {
    let rows: Vec<(i64,)> = ctx.all(
        "SELECT id FROM mail_notify_log WHERE idem_key = ?1",
        &[&key],
    )?;
    Ok(!rows.is_empty())
}

/// Record a decision; a second record for the same key is a no-op.
pub fn record<H>(
    ctx: &Ctx<'_, H>,
    key: &str,
    (kind, user): (Kind, &str),
    outbox_id: Option<i64>,
    skipped: Option<&str>,
    now_ms: i64,
) -> Result<bool, CapError> {
    let n = ctx.execute(
        "INSERT INTO mail_notify_log (idem_key, kind, user_id, outbox_id, skipped, created_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6) ON CONFLICT (idem_key) DO NOTHING",
        &[&key, &kind.as_str(), &user, &outbox_id, &skipped, &now_ms],
    )?;
    Ok(n == 1)
}

/// Skip reasons written to `skipped`.
pub const OFF: &str = "switched off";
pub const EMPTY: &str = "nothing to say";
pub const NO_NOTE: &str = "no note written";
pub const SUPERSEDED: &str = "a nearer reminder was due";
