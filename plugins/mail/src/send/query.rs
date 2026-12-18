//! Read-only outbox queries (status lookups, rate window).

use lilith_sdk::caps::{CapError, Ctx};

use super::Status;

/// Status of the row with `idem_key`, if any.
pub fn status<H>(ctx: &Ctx<'_, H>, idem_key: &str) -> Result<Option<Status>, CapError> {
    let rows: Vec<(String,)> = ctx.all(
        "SELECT status FROM mail_outbox WHERE idem_key = ?1",
        &[&idem_key],
    )?;
    Ok(rows.first().and_then(|r| Status::parse(&r.0)))
}

/// Messages sent since `since_ms` (rate-limit window).
pub fn sent_since<H>(ctx: &Ctx<'_, H>, since_ms: i64) -> Result<i64, CapError> {
    let rows: Vec<(i64,)> = ctx.all(
        "SELECT COUNT(*) FROM mail_outbox WHERE sent_ms IS NOT NULL AND sent_ms > ?1",
        &[&since_ms],
    )?;
    Ok(rows.first().map_or(0, |r| r.0))
}
