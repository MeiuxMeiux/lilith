//! Admin reports (DD-13): tables over a window of run starts (`from_ms..to_ms`; credits use
//! the credit's own time). Each report is `{ cols, rows }` for the panel and the CSV export.
//! Only ids, days, counts and cents leave here: no sealed household field is ever joined.

use std::collections::BTreeMap;

use lilith_store::{FromRow, Row};
use serde::Serialize;
use serde_json::Value;

use crate::model::{Error, Result, Seat, SEAT_COLS};
use crate::payment_mark::{last_method, paid_state};
use crate::Runs;

mod spec;
pub(crate) mod web;

use spec::spec;

/// One report: column names and rows of plain values.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Table {
    pub cols: Vec<&'static str>,
    pub rows: Vec<Vec<Value>>,
}

/// Every report kind, in panel order.
pub const KINDS: [&str; 8] = [
    "runs", "revenue", "paid", "balances", "checks", "waivers", "waitlist", "noshows",
];
/// Plus the credit ledger summary (window on the credit's own time).
pub const CREDITS: &str = "credits";
const DAY_MS: i64 = 86_400_000;

struct Cells(Vec<Value>);

impl FromRow for Cells {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        use rusqlite::types::Value as V;
        let n = r.as_ref().column_count();
        (0..n)
            .map(|i| {
                Ok(match r.get::<_, V>(i)? {
                    V::Integer(x) => Value::from(x),
                    V::Real(x) => Value::from(x),
                    V::Text(s) => Value::from(s),
                    V::Null | V::Blob(_) => Value::Null,
                })
            })
            .collect::<rusqlite::Result<_>>()
            .map(Cells)
    }
}

impl Runs {
    /// One report over run starts in `from_ms..to_ms` (unknown kind = `Unknown`).
    pub fn report(&self, kind: &str, from_ms: i64, to_ms: i64) -> Result<Table> {
        if kind == "paid" {
            return self.report_paid(from_ms, to_ms);
        }
        let (cols, q) = spec(kind).ok_or(Error::Unknown)?;
        let now = self.now();
        let rows = self
            .db
            .read(|t| t.all::<Cells>(&q, (from_ms, to_ms, now)))?;
        Ok(Table {
            cols,
            rows: rows.into_iter().map(|c| c.0).collect(),
        })
    }

    /// Paid state by method (addendum §4): seats counted by (state, latest method).
    fn report_paid(&self, from_ms: i64, to_ms: i64) -> Result<Table> {
        let q = format!(
            "SELECT {SEAT_COLS} FROM runs_seats WHERE state NOT IN ('held','waitlisted')
            AND run_id IN (SELECT id FROM runs_items WHERE starts_ms >= ?1 AND starts_ms < ?2)"
        );
        let mut by: BTreeMap<(String, String), (i64, i64)> = BTreeMap::new();
        self.db.read(|t| {
            for s in t.all::<Seat>(&q, (from_ms, to_ms))? {
                let p = paid_state(&s, last_method(t, &s.id)?.as_deref());
                let e = by
                    .entry((p.state, p.method.unwrap_or_default()))
                    .or_default();
                *e = (e.0 + 1, e.1 + s.paid_cents);
            }
            Ok(())
        })?;
        let rows = by
            .into_iter()
            .map(|((st, m), (n, c))| vec![st.into(), m.into(), n.into(), c.into()]);
        Ok(Table {
            cols: vec!["paid", "method", "seats", "paid_cents"],
            rows: rows.collect(),
        })
    }
}

/// Default window: from 30 days back to the far future.
pub(crate) fn window(now: i64, from: Option<i64>, to: Option<i64>) -> (i64, i64) {
    (from.unwrap_or(now - 30 * DAY_MS), to.unwrap_or(i64::MAX))
}
