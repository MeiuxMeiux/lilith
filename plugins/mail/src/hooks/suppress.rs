//! Append-only suppression list (`mail_suppressions`). The newest row per address wins;
//! un-suppress writes a new row with `active = 0`. Triggers in migration 0002 hold queued
//! outbox rows to a suppressed address (reason "suppressed"), so the drain never sends.
//! Since M8-04c a row holds the address only sealed plus its keyed hash (`addr` = hash);
//! every match is by hash, ordered by `COALESCE(copied_from, id)` (backfill copies).

use lilith_sdk::caps::{CapError, Ctx};

use crate::addr;
use crate::lists::Sealer;

/// Why an address was suppressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    HardBounce,
    Complaint,
    Manual,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::HardBounce => "hard_bounce",
            Self::Complaint => "complaint",
            Self::Manual => "manual",
        }
    }
}

/// Lowercased, trimmed address, or `None` when it cannot be an address.
pub fn normalize(addr: &str) -> Option<String> {
    let a = addr.trim().to_ascii_lowercase();
    let ok = a.len() <= 320 && a.contains('@') && !a.chars().any(|c| c.is_control());
    ok.then_some(a)
}

/// True when the newest row for `addr` is active.
pub fn is_suppressed<H>(ctx: &Ctx<'_, H>, s: &dyn Sealer, a: &str) -> Result<bool, CapError> {
    let Some(a) = normalize(a) else {
        return Ok(false);
    };
    let rows: Vec<(i64,)> = ctx.all(
        "SELECT active FROM mail_suppressions WHERE addr_hash = ?1
         ORDER BY COALESCE(copied_from, id) DESC LIMIT 1",
        &[&addr::hash(s, &a)],
    )?;
    Ok(rows.first().is_some_and(|r| r.0 == 1))
}

/// Suppress `addr` (no new row if it already is). Returns false for a bad address.
pub fn suppress<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    addr: &str,
    reason: Reason,
    provider_id: Option<&str>,
    now_ms: i64,
) -> Result<bool, CapError> {
    let Some(a) = normalize(addr) else {
        return Ok(false);
    };
    if !is_suppressed(ctx, s, &a)? {
        insert(ctx, s, &a, (1, reason.as_str()), provider_id, now_ms)?;
    }
    Ok(true)
}

/// Lift a suppression by appending an inactive row (history is kept).
pub fn unsuppress<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    addr: &str,
    now_ms: i64,
) -> Result<bool, CapError> {
    let Some(a) = normalize(addr) else {
        return Ok(false);
    };
    if is_suppressed(ctx, s, &a)? {
        insert(ctx, s, &a, (0, "unsuppress"), None, now_ms)?;
    }
    Ok(true)
}

fn insert<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    a: &str,
    (active, reason): (i64, &str),
    provider_id: Option<&str>,
    now_ms: i64,
) -> Result<(), CapError> {
    let (ct, hash) = addr::seal(s, a)?;
    ctx.execute(
        "INSERT INTO mail_suppressions (addr, addr_sealed, addr_hash, active, reason,
            provider_id, created_ms)
         VALUES (?1, ?2, ?1, ?3, ?4, ?5, ?6)",
        &[&hash, &ct, &active, &reason, &provider_id, &now_ms],
    )?;
    Ok(())
}
