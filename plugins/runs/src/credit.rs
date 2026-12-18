//! Guardian credits (addendum §6): granted by a cancel, a no-show rule or a rain check,
//! expiring after the policy's `credit_months`, spent at checkout oldest-expiry first.
//! Grants are keyed (one per cause and seat) so a repeat never doubles; a spend runs in one
//! `BEGIN IMMEDIATE` against the live balance so two checkouts can never spend it twice.

use lilith_store::{AuditEvent, Conn, FromRow, Row, Ulid};
use serde::Serialize;

use crate::model::{split, Error, Result, Seat, LIVE};
use crate::{tx, Runs};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Credit {
    pub id: String,
    pub cents: i64,
    pub left: i64,
    pub reason: String,
    pub seat: Option<String>,
    pub expires_ms: i64,
}

impl FromRow for Credit {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            cents: r.get(1)?,
            left: r.get(2)?,
            reason: r.get(3)?,
            seat: r.get(4)?,
            expires_ms: r.get(5)?,
        })
    }
}

/// Usable credits of `guardian` at `now` (not void, not expired, something left).
const USABLE: &str = "SELECT c.id, c.cents, c.cents - COALESCE((SELECT SUM(u.cents)
    FROM runs_credit_uses u WHERE u.credit_id = c.id), 0) AS left, c.reason, c.seat_id,
    c.expires_ms FROM runs_credits c WHERE c.guardian = ?1 AND c.void_ms IS NULL
    AND c.expires_ms > ?2 AND left > 0 ORDER BY c.expires_ms, c.at_ms";

/// Grant `cents` once per `key`; returns what was newly granted (0 on a repeat).
#[allow(clippy::too_many_arguments)]
pub(crate) fn grant(
    t: &Conn<'_>,
    s: &Seat,
    cents: i64,
    key: &str,
    reason: &str,
    months: i64,
    by: &str,
    now: i64,
) -> lilith_store::Result<i64> {
    if cents <= 0 {
        return Ok(0);
    }
    let n = t.execute(
        "INSERT OR IGNORE INTO runs_credits (id, guardian, cents, key, seat_id, reason,
         expires_ms, by_user, at_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        rusqlite::params![
            Ulid::new().to_string(),
            s.guardian,
            cents,
            key,
            s.id,
            reason,
            crate::policy_rules::expiry(now, months),
            by,
            now
        ],
    )?;
    Ok(if n == 1 { cents } else { 0 })
}

impl Runs {
    pub fn credits(&self, guardian: &str) -> Result<Vec<Credit>> {
        let now = self.now();
        Ok(self.db.read(|t| t.all(USABLE, (guardian, now)))?)
    }

    pub fn credit_balance(&self, guardian: &str) -> Result<i64> {
        Ok(self.credits(guardian)?.iter().map(|c| c.left).sum())
    }

    /// Checkout: spend the guardian's credits on their live seat, up to the balance due.
    /// Each credit used is a use row; the total is one `credit` payment. Returns cents spent.
    pub fn use_credit(&self, seat: &str, guardian: &str, by: &str) -> Result<i64> {
        let now = self.now();
        self.db.write_audited(|t| {
            let q = format!(
                "SELECT {} FROM runs_seats WHERE id = ?1 AND state IN {LIVE}",
                crate::model::SEAT_COLS
            );
            let s = match t.opt::<Seat>(&q, [seat])? {
                Some(s) if s.guardian == guardian => s,
                Some(_) => return Ok((Err(Error::NotGuardian), None)),
                None => return split(Err(Error::State)).map(|r| (r, None)),
            };
            let mut due = (s.total_cents - s.paid_cents).max(0);
            let mut spent = 0;
            for c in t.all::<Credit>(USABLE, (guardian, now))? {
                let take = c.left.min(due);
                if take <= 0 {
                    break;
                }
                t.execute(
                    "INSERT INTO runs_credit_uses (credit_id, seat_id, cents, by_user, at_ms)
                     VALUES (?1, ?2, ?3, ?4, ?5) ON CONFLICT (credit_id, seat_id)
                     DO UPDATE SET cents = cents + excluded.cents",
                    rusqlite::params![c.id, seat, take, by, now],
                )?;
                (due, spent) = (due - take, spent + take);
            }
            if spent == 0 {
                return Ok((Ok(0), None));
            }
            t.execute(
                "INSERT INTO runs_payments (id, seat_id, method, cents, note, by_user, at_ms)
                 VALUES (?1, ?2, 'credit', ?3, 'credit applied', ?4, ?5)",
                rusqlite::params![Ulid::new().to_string(), seat, spent, by, now],
            )?;
            t.execute(
                "UPDATE runs_seats SET paid_cents = paid_cents + ?2, updated_ms = ?3 WHERE id = ?1",
                (seat, spent, now),
            )?;
            tx::event(
                t,
                seat,
                "credit_used",
                Some(&s.state),
                &s.state,
                by,
                &spent.to_string(),
                now,
            )?;
            let a = AuditEvent {
                actor: by.into(),
                action: "runs.credit_used".into(),
                target: format!("runs_seat:{seat}"),
                data: serde_json::json!({ "cents": spent, "guardian": guardian }).to_string(),
            };
            Ok((Ok(spent), Some(a)))
        })?
    }
}
