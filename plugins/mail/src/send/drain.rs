//! The `mail.send` job body: drain queued rows to Postmark, one at a time.
//!
//! Before each message: kill switch (live), rate window, per-run cap. A refused budget
//! (the ledger's $0 default cap, surfaced by egress) parks the row as `held`; a capability
//! denial stops the drain. Transient failures go back to `queued` until [`MAX_ATTEMPTS`].
//! Each drain first runs the (idempotent) [`backfill`], so a legacy plaintext suppression
//! is hash-matched before any claim. The recipient is opened in zeroizing memory only.
//! Test mode ([`testmode`]) is read live per message: a held recipient never reaches egress.

use lilith_sdk::caps::{CapError, Ctx};

use super::backfill::{self, BATCH};
use super::outbox::{self, Claimed};
use super::postmark::{self, Outcome};
use super::{headers, settings, stale, testmode, Status, MAX_ATTEMPTS, TOKEN_SECRET};
use crate::lists::Sealer;

/// Rate limits for one drain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Messages per rolling minute across runs (counted from `sent_ms`).
    pub per_minute: i64,
    /// Messages this run may attempt; the job runs again for the rest.
    pub per_run: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            per_minute: 60,
            per_run: 25,
        }
    }
}

/// Why a drain stopped, and what it did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drained {
    pub sent: usize,
    pub failed: usize,
    pub held: usize,
    pub retried: usize,
    /// Rows found stuck in `sending` and parked as `held` ([`stale`]), never re-sent.
    pub stuck: usize,
    /// The kill switch was on when the drain looked.
    pub killed: bool,
    /// The rate window or per-run cap was reached.
    pub limited: bool,
}

/// Drain the outbox through `ctx` (the plugin's capability context).
pub async fn drain<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    lim: Limits,
    now_ms: i64,
) -> Result<Drained, CapError> {
    backfill::run(ctx, s, BATCH, now_ms)?;
    let mut d = Drained {
        stuck: stale::park(ctx, now_ms)?,
        ..Drained::default()
    };
    let mut tried = 0;
    loop {
        if settings::killed(ctx)? {
            d.killed = true;
            return Ok(d);
        }
        let in_window = outbox::sent_since(ctx, now_ms - 60_000)?;
        if tried >= lim.per_run || in_window >= lim.per_minute {
            d.limited = true;
            return Ok(d);
        }
        let Some(row) = outbox::claim(ctx, now_ms)? else {
            return Ok(d);
        };
        tried += 1;
        send_one(ctx, s, row, &mut d, now_ms).await?;
    }
}

async fn send_one<H>(
    ctx: &Ctx<'_, H>,
    s: &dyn Sealer,
    row: Claimed,
    d: &mut Drained,
    now: i64,
) -> Result<(), CapError> {
    // Grant + presence check; the handle stays opaque and is never rendered.
    let handle = ctx.secret(TOKEN_SECRET);
    if let Err(e) = handle {
        outbox::finish(ctx, row.id, Status::Queued, Some("token unavailable"), now)?;
        return Err(e);
    }
    let m = &row.message;
    let prepared = headers::wire(s, &m.headers, m.unsub.as_ref())
        .and_then(|hs| row.open_to(s).map(|to| (to, hs)));
    let (to, hs) = match prepared {
        Ok(p) => p,
        Err(e) => {
            // A refused header or an unreadable address never sends and is not retried.
            outbox::finish(ctx, row.id, Status::Failed, Some(&e.to_string()), now)?;
            d.failed += 1;
            return Ok(());
        }
    };
    if testmode::state(ctx)?.holds(&to) {
        // Test mode: parked for a human, never handed to egress, never retried.
        outbox::finish(ctx, row.id, Status::Held, Some(testmode::HELD), now)?;
        d.held += 1;
        return Ok(());
    }
    let res = ctx.http(postmark::request(m, &to, &hs)).await;
    drop(to);
    let (status, detail) = match res {
        Ok(r) => match postmark::outcome(&r) {
            Outcome::Sent(id) => (Status::Sent, id),
            Outcome::Rejected(why) => (Status::Failed, why),
            Outcome::Transient(why) => retry(row.attempts, why),
        },
        Err(CapError::Backend(why)) if why.contains("ledger refused") => (Status::Held, why),
        Err(CapError::Backend(why)) => retry(row.attempts, why),
        Err(e) => {
            outbox::finish(ctx, row.id, Status::Held, Some("capability denied"), now)?;
            return Err(e);
        }
    };
    outbox::finish(ctx, row.id, status, Some(&detail), now)?;
    match status {
        Status::Sent => d.sent += 1,
        Status::Failed => d.failed += 1,
        Status::Held => d.held += 1,
        _ => d.retried += 1,
    }
    Ok(())
}

fn retry(attempts: i64, why: String) -> (Status, String) {
    if attempts >= MAX_ATTEMPTS {
        (Status::Failed, why)
    } else {
        (Status::Queued, why)
    }
}
