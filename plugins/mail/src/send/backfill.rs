//! One-shot, idempotent, resumable sealing of legacy plaintext addresses (M8-04c).
//!
//! - Outbox: each legacy row is sealed and blanked by one UPDATE (`to_addr = ''`), guarded
//!   by `to_sealed IS NULL`, so a crash mid-run resumes and a second run is a no-op.
//!   Setting `to_hash` fires the 0004 trigger, so a queued row to a suppressed address
//!   is held at once.
//! - Suppressions: 0002 freezes every UPDATE, so each legacy row gets a sealed copy row
//!   (`copied_from` unique, `ON CONFLICT DO NOTHING`) that sorts where its original did.
//!   Copies go newest first, so an older "active" copy never briefly wins and holds mail
//!   for an address whose newest state is lifted.
//!   The legacy plaintext row itself cannot be blanked (keeper item). Nothing is deleted.

use lilith_sdk::caps::{CapError, Ctx};

use crate::addr;
use crate::lists::Sealer;

/// Rows sealed per statement batch.
pub const BATCH: i64 = 100;

/// What one run sealed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Backfilled {
    pub outbox: usize,
    pub suppressions: usize,
}

/// Seal every legacy row, `batch` at a time, until none is left.
pub fn run<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    batch: i64,
    now_ms: i64,
) -> Result<Backfilled, CapError> {
    let mut b = Backfilled::default();
    loop {
        let o = outbox(ctx, s, batch, now_ms)?;
        let p = suppressions(ctx, s, batch)?;
        b.outbox += o;
        b.suppressions += p;
        if o == 0 && p == 0 {
            return Ok(b);
        }
    }
}

fn outbox<H>(ctx: &Ctx<'_, H>, s: &dyn Sealer, batch: i64, now: i64) -> Result<usize, CapError> {
    let rows: Vec<(i64, String)> = ctx.all(
        "SELECT id, to_addr FROM mail_outbox WHERE to_sealed IS NULL AND to_addr <> ''
         ORDER BY id LIMIT ?1",
        &[&batch],
    )?;
    let mut n = 0;
    for (id, to) in rows {
        let to = zeroize::Zeroizing::new(to);
        let (ct, hash) = addr::seal(s, &to)?;
        n += ctx.execute(
            "UPDATE mail_outbox SET to_sealed = ?2, to_hash = ?3, to_addr = '', updated_ms = ?4
             WHERE id = ?1 AND to_sealed IS NULL",
            &[&id, &ct, &hash, &now],
        )?;
    }
    Ok(n)
}

type Legacy = (i64, String, i64, String);

fn suppressions<H>(ctx: &Ctx<'_, H>, s: &dyn Sealer, batch: i64) -> Result<usize, CapError> {
    let rows: Vec<Legacy> = ctx.all(
        "SELECT id, addr, active, reason FROM mail_suppressions l
         WHERE addr_sealed IS NULL AND NOT EXISTS
            (SELECT 1 FROM mail_suppressions c WHERE c.copied_from = l.id)
         ORDER BY id DESC LIMIT ?1",
        &[&batch],
    )?;
    let mut n = 0;
    for (id, a, active, reason) in rows {
        let more: Vec<(Option<String>, i64)> = ctx.all(
            "SELECT provider_id, created_ms FROM mail_suppressions WHERE id = ?1",
            &[&id],
        )?;
        let Some((provider, created)) = more.into_iter().next() else {
            continue;
        };
        let a = zeroize::Zeroizing::new(a);
        let (ct, hash) = addr::seal(s, &a)?;
        n += ctx.execute(
            "INSERT INTO mail_suppressions (addr, addr_sealed, addr_hash, active, reason,
                provider_id, created_ms, copied_from)
             VALUES (?1, ?2, ?1, ?3, ?4, ?5, ?6, ?7) ON CONFLICT (copied_from) DO NOTHING",
            &[&hash, &ct, &active, &reason, &provider, &created, &id],
        )?;
    }
    Ok(n)
}
