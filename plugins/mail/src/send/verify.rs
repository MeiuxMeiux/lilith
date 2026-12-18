//! Forward targets: added unverified with a one-time link token (only its hash is
//! stored), confirmed by that token. While test mode is on, only an allowlisted target
//! can verify, so nothing is ever forwarded to an outside address before the owner's "go".

use lilith_sdk::caps::{CapError, Ctx};
use sha2::{Digest, Sha256};

use super::testmode;

/// Why adding or verifying a target was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    BadTarget,
    UnknownToken,
    /// Test mode is on and the target is not on the allowlist.
    TestMode,
}

fn hash(token: &str) -> String {
    Sha256::digest(token.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// Add an unverified target; returns `(forward id, verify token)`. The token is shown
/// once (put in the verify link) and only its hash is stored. Re-adding mints a new token.
pub fn add<H>(
    ctx: &Ctx<'_, H>,
    address: i64,
    target: &str,
    now_ms: i64,
) -> Result<Result<(i64, String), Refused>, CapError> {
    let target = target.trim().to_ascii_lowercase();
    if !testmode::plain(&target) {
        return Ok(Err(Refused::BadTarget));
    }
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| CapError::Backend(format!("random: {e}")))?;
    let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
    ctx.execute(
        "INSERT INTO mail_forwards (address_id, target, token_hash, created_ms)
         VALUES (?1, ?2, ?3, ?4) ON CONFLICT (address_id, target)
         DO UPDATE SET token_hash = excluded.token_hash",
        &[&address, &target, &hash(&token), &now_ms],
    )?;
    let id: Vec<(i64,)> = ctx.all(
        "SELECT id FROM mail_forwards WHERE address_id = ?1 AND target = ?2",
        &[&address, &target],
    )?;
    Ok(Ok((id.first().map_or(0, |r| r.0), token)))
}

/// Confirm a target by its link token (idempotent once verified).
pub fn verify<H>(
    ctx: &Ctx<'_, H>,
    token: &str,
    now_ms: i64,
) -> Result<Result<i64, Refused>, CapError> {
    let rows: Vec<(i64, String)> = ctx.all(
        "SELECT id, target FROM mail_forwards WHERE token_hash = ?1",
        &[&hash(token.trim())],
    )?;
    let Some((id, target)) = rows.into_iter().next() else {
        return Ok(Err(Refused::UnknownToken));
    };
    if testmode::state(ctx)?.holds(&target) {
        return Ok(Err(Refused::TestMode));
    }
    ctx.execute(
        "UPDATE mail_forwards SET verified_ms = COALESCE(verified_ms, ?2) WHERE id = ?1",
        &[&id, &now_ms],
    )?;
    Ok(Ok(id))
}
