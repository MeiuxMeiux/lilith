//! NIGHT-LILITH-03: a row left `sending` (a crash mid-send) is parked for a human, never
//! re-sent. At the start of each drain, rows `sending` for longer than [`LEASE_MS`] move to
//! `held` with [`STUCK`] as the reason, in one UPDATE (no delete). Nothing requeues them
//! automatically: the admin's requeue is the only way back, since the provider may
//! already have the message and a retry could send it twice.

use lilith_sdk::caps::{CapError, Ctx};

/// How long a claim may stay `sending` before it counts as stuck (15 minutes).
pub const LEASE_MS: i64 = 15 * 60 * 1000;
/// `last_error` on a parked row.
pub const STUCK: &str = "stuck in sending";

/// Park every row `sending` since before `now_ms - LEASE_MS`. Returns how many moved.
pub fn park<H>(ctx: &Ctx<'_, H>, now_ms: i64) -> Result<usize, CapError> {
    ctx.execute(
        "UPDATE mail_outbox SET status = 'held', last_error = ?1, updated_ms = ?2
         WHERE status = 'sending' AND updated_ms < ?3",
        &[&STUCK, &now_ms, &(now_ms - LEASE_MS)],
    )
}
