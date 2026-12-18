//! Cancellation and refunds as data: `runs_refund_tiers` maps hours before the start to a
//! percent of what was paid (seeded 72 h 100%, 24 h 50%, else 0%); an operator cancel
//! (rain check) uses `operator_refund_pct`. The refund owed is recorded on the seat;
//! paying it out is the payments seam (DD-12). Policy cancels live in [`crate::cancel`]; an
//! untouched credit can turn back into a refund on request ([`Runs::credit_to_refund`]).

use crate::model::{Error, Result, Seat, LIVE};
use crate::{run, tx, waitlist, Runs};

/// Percent refunded `hours` before the start under `tiers` (min_hours, pct).
pub fn pct_for(tiers: &[(i64, i64)], hours: i64) -> i64 {
    let mut best = (i64::MIN, 0);
    for &(min, pct) in tiers {
        if hours >= min && min > best.0 {
            best = (min, pct);
        }
    }
    best.1.clamp(0, 100)
}

impl Runs {
    pub fn refund_tiers(&self) -> Result<Vec<(i64, i64)>> {
        let q = "SELECT min_hours, pct FROM runs_refund_tiers ORDER BY min_hours DESC";
        Ok(self.db.read(|t| t.all(q, []))?)
    }

    /// Replace one tier (or add it); policy stays data.
    pub fn set_refund_tier(&self, min_hours: i64, pct: i64) -> Result<()> {
        if min_hours < 0 || !(0..=100).contains(&pct) {
            return Err(Error::Invalid("bad tier".into()));
        }
        self.db.write(|t| {
            t.execute(
                "INSERT INTO runs_refund_tiers (min_hours, pct) VALUES (?1, ?2)
                 ON CONFLICT (min_hours) DO UPDATE SET pct = excluded.pct",
                (min_hours, pct),
            )
        })?;
        Ok(())
    }

    /// Tier cancel: the refund owed follows the tiers. Not the guardian route, which follows
    /// the seat's 48 h policy ([`Runs::cancel_pick`], DD-45).
    pub fn cancel(&self, seat_id: &str, by: &str) -> Result<Seat> {
        let now = self.now();
        self.db.write(|t| {
            let s = match tx::seat(t, seat_id) {
                Ok(s) => s,
                Err(e) => return Ok(Err(e)),
            };
            if !["held", "pending_checks", "confirmed"].contains(&s.state.as_str()) {
                return Ok(Err(Error::State));
            }
            let r = run::get(t, &s.run).map_err(crate::model::store)?;
            let tiers: Vec<(i64, i64)> =
                t.all("SELECT min_hours, pct FROM runs_refund_tiers", [])?;
            let pct = pct_for(&tiers, (r.starts_ms - now).div_euclid(3_600_000));
            let refund = s.paid_cents * pct / 100;
            t.execute(
                "UPDATE runs_seats SET state = 'cancelled', hold_until = NULL, refund_cents = ?2,
                 updated_ms = ?3 WHERE id = ?1",
                (seat_id, refund, now),
            )?;
            tx::event(
                t,
                seat_id,
                "cancel",
                Some(&s.state),
                "cancelled",
                by,
                &format!("{pct}%"),
                now,
            )?;
            waitlist::settle(t, self, &r, now).map_err(crate::model::store)?;
            Ok(tx::seat(t, seat_id))
        })?
    }

    /// Operator cancel: the run is cancelled and every live seat is rain-checked with the
    /// operator refund percent recorded. Returns the affected seats.
    pub fn rain_check(&self, run_id: &str, by: &str) -> Result<Vec<Seat>> {
        let now = self.now();
        self.db.write(|t| {
            let c = crate::config::load(t)?;
            if let Err(e) = run::get(t, run_id) {
                return Ok(Err(e));
            }
            t.execute("UPDATE runs_items SET cancelled = 1, open = 0 WHERE id = ?1", [run_id])?;
            let q = format!("SELECT id, state, paid_cents FROM runs_seats WHERE run_id = ?1 AND state IN {LIVE}");
            let seats: Vec<(String, String, i64)> = t.all(&q, [run_id])?;
            let mut out = Vec::new();
            for (id, st, paid) in seats {
                t.execute(
                    "UPDATE runs_seats SET state = 'rain_checked', hold_until = NULL,
                     refund_cents = ?2, updated_ms = ?3 WHERE id = ?1",
                    (&id, paid * c.operator_refund_pct / 100, now),
                )?;
                tx::event(t, &id, "rain_check", Some(&st), "rain_checked", by, "", now)?;
                out.push(tx::seat(t, &id).map_err(crate::model::store)?);
            }
            t.execute(
                "UPDATE runs_waitlist SET state = 'expired' WHERE run_id = ?1
                 AND state IN ('waiting','offered')",
                [run_id],
            )?;
            Ok(Ok(out))
        })?
    }

    /// Refund on request (after a rain check or cancel): an untouched, unexpired credit is voided and its seat records
    /// the refund owed instead (paying it out is the payments seam).
    pub fn credit_to_refund(&self, credit: &str, by: &str) -> Result<Seat> {
        let now = self.now();
        self.db.write(|t| {
            let q = "SELECT seat_id, cents FROM runs_credits c WHERE id = ?1 AND void_ms IS NULL
                     AND expires_ms > ?2 AND seat_id IS NOT NULL AND NOT EXISTS
                     (SELECT 1 FROM runs_credit_uses u WHERE u.credit_id = c.id)";
            let Some((seat, cents)) = t.opt::<(String, i64)>(q, (credit, now))? else {
                return Ok(Err(Error::State));
            };
            t.execute("UPDATE runs_credits SET void_ms = ?2 WHERE id = ?1", (credit, now))?;
            t.execute(
                "UPDATE runs_seats SET refund_cents = refund_cents + ?2, updated_ms = ?3 WHERE id = ?1",
                (&seat, cents, now),
            )?;
            let st = tx::seat(t, &seat).map_err(crate::model::store)?;
            tx::event(t, &seat, "credit_to_refund", Some(&st.state), &st.state, by, &cents.to_string(), now)?;
            Ok(Ok(st))
        })?
    }
}
