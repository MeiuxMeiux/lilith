//! Book a slot: one `BEGIN IMMEDIATE` holds the status check, the quote expiry, the
//! rules (read live), the day cap, the overlap check and the inserts, so two callers can
//! never both win a slot. The `intake_bookings_no_overlap` trigger and the unique start
//! index refuse an overlap again at the database level, whatever the caller does.

use lilith_store::Ulid;

use crate::error::{IntakeError, Result};
use crate::intake::Intake;
use crate::machine::Action;
use crate::model::Booking;
use crate::slot;
use crate::tx;

impl Intake {
    /// Book `start_ms` (UTC) for a quoted inquiry using its newest quote; opens the
    /// project link row in the same transaction.
    pub fn book(&self, id: Ulid, start_ms: i64) -> Result<Booking> {
        let rules = self.rules();
        let now = self.now();
        let s = slot::check(&rules, now, start_ms)?;
        let (bid, pid) = (Ulid::new(), Ulid::new());
        let quote = self.store.write(|t| {
            let step = match tx::plan(t, id, Action::Book) {
                Ok(s) => s,
                Err(e) => return Ok(Err(e)),
            };
            let Some((qid, _, _, expires_ms)) = tx::latest_quote(t, id)? else {
                return Ok(Err(IntakeError::NoQuote));
            };
            if expires_ms <= now {
                return Ok(Err(IntakeError::QuoteExpired {
                    expired_ms: expires_ms,
                }));
            }
            let (on_day,) = t.one::<(i64,)>(
                "SELECT COUNT(*) FROM intake_bookings WHERE day = ?1",
                [&s.day],
            )?;
            if on_day >= i64::from(rules.max_per_day) {
                return Ok(Err(IntakeError::DayFull {
                    date: s.day.clone(),
                    max: rules.max_per_day,
                }));
            }
            let clash = t.opt::<(String,)>(
                "SELECT id FROM intake_bookings WHERE start_ms < ?2 AND ?1 < end_ms LIMIT 1",
                (s.start_ms, s.end_ms),
            )?;
            if clash.is_some() || self.shared_busy(t, s.start_ms, s.end_ms)? {
                return Ok(Err(IntakeError::Taken));
            }
            t.execute(
                "INSERT INTO intake_bookings
                 (id, inquiry_id, quote_id, start_ms, end_ms, day, tz, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                (bid, id, qid, s.start_ms, s.end_ms, &s.day, &rules.tz, now),
            )?;
            t.execute(
                "INSERT INTO intake_projects (id, inquiry_id, booking_id, created_ms)
                 VALUES (?1, ?2, ?3, ?4)",
                (pid, id, bid, now),
            )?;
            tx::apply(t, id, Action::Book, step, now)?;
            Ok(Ok(qid))
        })??;
        Ok(Booking {
            id: bid,
            project: pid,
            quote,
            start_ms: s.start_ms,
            end_ms: s.end_ms,
            day: s.day,
            tz: rules.tz,
        })
    }

    /// Booked slots `[start_ms, end_ms)` that overlap `[from_ms, to_ms)`, by start.
    pub fn booked(&self, from_ms: i64, to_ms: i64) -> Result<Vec<(i64, i64)>> {
        Ok(self.store.read(|t| {
            t.all(
                "SELECT start_ms, end_ms FROM intake_bookings
                 WHERE start_ms < ?2 AND ?1 < end_ms ORDER BY start_ms",
                (from_ms, to_ms),
            )
        })?)
    }
}
