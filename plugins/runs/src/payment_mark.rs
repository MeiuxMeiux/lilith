//! Per-seat paid state (addendum §4) and the manual mark: method, amount, note, who, when,
//! each one a payment row, a seat event and an audit event. Card payments arrive as method
//! `stripe` from the pay adapter (DD-12); `comp` with no amount settles the balance due.

use lilith_store::{AuditEvent, Conn, Ulid};
use serde::Serialize;

use crate::model::{split, Error, Result, Seat};
use crate::{tx, Runs};

/// Accepted payment methods.
pub const METHODS: [&str; 5] = ["stripe", "cash", "cashapp", "comp", "credit"];

/// unpaid | partial | paid | refunded | credit, plus the latest method when any.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Paid {
    pub state: String,
    pub method: Option<String>,
}

/// One payment row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Payment {
    pub method: String,
    pub cents: i64,
    pub note: String,
    pub by: String,
    pub at_ms: i64,
}

impl lilith_store::FromRow for Payment {
    fn from_row(r: &lilith_store::Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            method: r.get(0)?,
            cents: r.get(1)?,
            note: r.get(2)?,
            by: r.get(3)?,
            at_ms: r.get(4)?,
        })
    }
}

/// Paid state from the frozen totals and the latest method.
pub fn paid_state(s: &Seat, last: Option<&str>) -> Paid {
    let state = if s.refund_cents > 0 {
        "refunded"
    } else if s.paid_cents >= s.total_cents && (s.paid_cents > 0 || last.is_some()) {
        if last == Some("credit") {
            "credit"
        } else {
            "paid"
        }
    } else if s.paid_cents > 0 {
        "partial"
    } else {
        "unpaid"
    };
    Paid {
        state: state.into(),
        method: last.map(str::to_string),
    }
}

pub(crate) fn last_method(t: &Conn<'_>, seat: &str) -> lilith_store::Result<Option<String>> {
    let m = t.opt::<(String,)>(
        "SELECT method FROM runs_payments WHERE seat_id = ?1 ORDER BY at_ms DESC, rowid DESC LIMIT 1",
        [seat],
    )?;
    Ok(m.map(|(m,)| m))
}

impl Runs {
    /// Record a payment. `cents = None` means the balance due (comp/credit settling a seat).
    pub fn mark(
        &self,
        seat: &str,
        method: &str,
        cents: Option<i64>,
        note: &str,
        by: &str,
    ) -> Result<Seat> {
        if !METHODS.contains(&method) || note.len() > 500 || cents.is_some_and(|c| c <= 0) {
            return Err(Error::Invalid(format!(
                "method one of {METHODS:?}, cents > 0, note <= 500"
            )));
        }
        let now = self.now();
        self.db.write_audited(|t| {
            let s = match tx::seat(t, seat) {
                Ok(s) => s,
                Err(e) => return split(Err(e)).map(|r| (r, None)),
            };
            let cents = cents.unwrap_or((s.total_cents - s.paid_cents).max(0));
            t.execute(
                "INSERT INTO runs_payments (id, seat_id, method, cents, note, by_user, at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                rusqlite::params![Ulid::new().to_string(), seat, method, cents, note, by, now],
            )?;
            t.execute(
                "UPDATE runs_seats SET paid_cents = paid_cents + ?2, updated_ms = ?3 WHERE id = ?1",
                (seat, cents, now),
            )?;
            let line = format!("{method} {cents} {note}");
            tx::event(
                t,
                seat,
                "paid",
                Some(&s.state),
                &s.state,
                by,
                line.trim(),
                now,
            )?;
            let a = AuditEvent {
                actor: by.into(),
                action: "runs.paid".into(),
                target: format!("runs_seat:{seat}"),
                data: serde_json::json!({ "method": method, "cents": cents, "note": note })
                    .to_string(),
            };
            Ok((tx::seat(t, seat), Some(a)))
        })?
    }

    /// The seat's paid state now.
    pub fn paid(&self, seat: &str) -> Result<Paid> {
        self.db.read(|t| {
            let s = match tx::seat(t, seat) {
                Ok(s) => s,
                Err(e) => return split(Err(e)),
            };
            Ok(Ok(paid_state(&s, last_method(t, seat)?.as_deref())))
        })?
    }

    /// Payment rows for a seat, oldest first.
    pub fn payments(&self, seat: &str) -> Result<Vec<Payment>> {
        let q = "SELECT method, cents, note, by_user, at_ms FROM runs_payments WHERE seat_id = ?1
                 ORDER BY at_ms, rowid";
        Ok(self.db.read(|t| t.all(q, [seat]))?)
    }
}
