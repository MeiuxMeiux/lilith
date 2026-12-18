//! Manual mark-paid (cash, transfer, comp...): a payment row with method, amount, note
//! and who, plus a seat event. Card payments plug in through lilith-pay later (DD-12).

use lilith_pay::Money;
use lilith_store::Ulid;

use crate::model::{Error, Result, Seat};
use crate::{tx, Runs};

impl Runs {
    pub fn mark_paid(
        &self,
        seat_id: &str,
        method: &str,
        amount: Money,
        note: &str,
        by: &str,
    ) -> Result<Seat> {
        let cents = amount
            .positive()
            .map_err(|e| Error::Invalid(e.to_string()))?
            .cents();
        if method.trim().is_empty() || method.len() > 32 || note.len() > 500 {
            return Err(Error::Invalid("method 1..32, note <= 500".into()));
        }
        let now = self.now();
        self.db.write(|t| {
            let s = match tx::seat(t, seat_id) {
                Ok(s) => s,
                Err(e) => return Ok(Err(e)),
            };
            t.execute(
                "INSERT INTO runs_payments (id, seat_id, method, cents, note, by_user, at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![
                    Ulid::new().to_string(),
                    seat_id,
                    method,
                    cents,
                    note,
                    by,
                    now
                ],
            )?;
            t.execute(
                "UPDATE runs_seats SET paid_cents = paid_cents + ?2, updated_ms = ?3 WHERE id = ?1",
                (seat_id, cents, now),
            )?;
            tx::event(
                t,
                seat_id,
                "paid",
                Some(&s.state),
                &s.state,
                by,
                &format!("{method} {cents}"),
                now,
            )?;
            Ok(tx::seat(t, seat_id))
        })?
    }
}
