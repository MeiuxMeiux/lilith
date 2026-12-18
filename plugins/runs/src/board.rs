//! The booking board for one run (addendum §4): rows = seats, columns = paid state + each
//! active check (with who/when), filters, bulk actions and a CSV export whose cells are
//! quoted and formula-defused.

use serde::{Deserialize, Serialize};

use crate::model::{Result, Seat, SEAT_COLS};
use crate::payment_mark::{last_method, paid_state, Paid};
use crate::reqcheck::Check;
use crate::Runs;

/// One check cell: green or not, and who set it when (None = never set).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cell {
    pub check: String,
    pub ok: bool,
    pub by: Option<String>,
    pub at_ms: Option<i64>,
}

/// One board row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    pub seat: Seat,
    pub paid: Paid,
    pub checks: Vec<Cell>,
}

/// Board filters; all set fields must match. `unmet` = this check is not green.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Filter {
    pub state: Option<String>,
    pub paid: Option<String>,
    pub unmet: Option<String>,
}

impl Filter {
    fn keep(&self, l: &Line) -> bool {
        self.state.as_ref().is_none_or(|s| *s == l.seat.state)
            && self.paid.as_ref().is_none_or(|p| *p == l.paid.state)
            && self
                .unmet
                .as_ref()
                .is_none_or(|c| l.checks.iter().any(|x| x.check == *c && !x.ok))
    }
}

impl Runs {
    /// The board for `run` (active checks only), oldest seat first, filtered.
    pub fn board_rows(&self, run: &str, f: &Filter) -> Result<Vec<Line>> {
        let checks: Vec<Check> = self.checks()?.into_iter().filter(|c| c.active).collect();
        let q = format!(
            "SELECT {SEAT_COLS} FROM runs_seats WHERE run_id = ?1 ORDER BY created_ms, rowid"
        );
        let lines = self.db.read(|t| {
            let seats: Vec<Seat> = t.all(&q, [run])?;
            let mut out = Vec::with_capacity(seats.len());
            for s in seats {
                let set: Vec<(String, bool, String, i64)> = t.all(
                    "SELECT check_id, ok, by_user, at_ms FROM runs_seat_checks WHERE seat_id = ?1",
                    [&s.id],
                )?;
                let cells = checks
                    .iter()
                    .map(|c| match set.iter().find(|x| x.0 == c.id) {
                        Some((_, ok, by, at)) => Cell {
                            check: c.id.clone(),
                            ok: *ok,
                            by: Some(by.clone()),
                            at_ms: Some(*at),
                        },
                        None => Cell {
                            check: c.id.clone(),
                            ok: false,
                            by: None,
                            at_ms: None,
                        },
                    })
                    .collect();
                let paid = paid_state(&s, last_method(t, &s.id)?.as_deref());
                out.push(Line {
                    seat: s,
                    paid,
                    checks: cells,
                });
            }
            Ok(out)
        })?;
        Ok(lines.into_iter().filter(|l| f.keep(l)).collect())
    }

    /// Set one check on many seats; one result per seat, in order.
    pub fn bulk_check(
        &self,
        seats: &[String],
        check: &str,
        ok: bool,
        by: &str,
    ) -> Vec<(String, Result<()>)> {
        seats
            .iter()
            .map(|s| (s.clone(), self.set_check(s, check, ok, "bulk", by)))
            .collect()
    }

    /// Confirm many seats through the checks gate; one result per seat, in order.
    pub fn bulk_confirm(&self, seats: &[String], by: &str) -> Vec<(String, Result<Seat>)> {
        seats
            .iter()
            .map(|s| (s.clone(), self.confirm_checked(s, by)))
            .collect()
    }
}
