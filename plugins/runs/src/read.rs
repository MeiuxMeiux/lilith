//! Reads: the public summary (seats left and price only, never who), a guardian's own
//! seats, and the staff board for one run.

use serde::Serialize;

use crate::model::{Result, Seat, SEAT_COLS};
use crate::{config, run, tx, Runs};

/// What anyone may see about a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Summary {
    pub id: String,
    pub day: String,
    pub starts_ms: i64,
    pub ends_ms: i64,
    pub tz: String,
    pub capacity: i64,
    pub seats_left: i64,
    pub list_cents: i64,
    pub promo: Option<String>,
    pub price_cents: i64,
}

impl Runs {
    /// Open, not cancelled runs that have not started, by start.
    pub fn public_runs(&self) -> Result<Vec<Summary>> {
        let now = self.now();
        let ids: Vec<String> = self
            .runs(now, i64::MAX)?
            .into_iter()
            .filter(|r| r.open && !r.cancelled && r.starts_ms > now)
            .map(|r| r.id)
            .collect();
        ids.iter().map(|id| self.summary(id)).collect()
    }

    /// One run's public summary (closed runs read as not found).
    pub fn summary(&self, id: &str) -> Result<Summary> {
        let now = self.now();
        self.db.read(|t| {
            let c = config::load(t)?;
            let r = match run::get(t, id) {
                Ok(r) if r.open && !r.cancelled => r,
                Ok(_) => return Ok(Err(crate::Error::Unknown)),
                Err(e) => return Ok(Err(e)),
            };
            let cap = tx::capacity(&c, self.crew.as_ref(), &r);
            let left = (cap - tx::taken(t, id, now)?).max(0);
            let q = crate::price::quote(t, &c, &r, ("", ""), None, now);
            Ok(q.map(|q| Summary {
                id: r.id,
                day: r.day,
                starts_ms: r.starts_ms,
                ends_ms: r.ends_ms,
                tz: r.tz,
                capacity: cap,
                seats_left: left,
                list_cents: q.list_cents,
                promo: q.promo,
                price_cents: q.price_cents,
            }))
        })?
    }

    pub fn seat(&self, id: &str) -> Result<Seat> {
        self.db.read(|t| Ok(tx::seat(t, id)))?
    }

    /// A guardian's seats, newest first.
    pub fn my_seats(&self, guardian: &str) -> Result<Vec<Seat>> {
        let q = format!(
            "SELECT {SEAT_COLS} FROM runs_seats WHERE guardian = ?1 ORDER BY created_ms DESC, id"
        );
        Ok(self.db.read(|t| t.all(&q, [guardian]))?)
    }

    /// Every seat on a run (staff board), oldest first.
    pub fn board(&self, run: &str) -> Result<Vec<Seat>> {
        let q = format!(
            "SELECT {SEAT_COLS} FROM runs_seats WHERE run_id = ?1 ORDER BY created_ms, rowid"
        );
        Ok(self.db.read(|t| t.all(&q, [run]))?)
    }

    /// (action, from, to, by, note) events for a seat, oldest first.
    pub fn seat_events(&self, seat: &str) -> Result<Vec<(String, String, String, String)>> {
        let q = "SELECT action, COALESCE(from_s, ''), to_s, by_user || '|' || note FROM runs_events
                 WHERE seat_id = ?1 ORDER BY id";
        Ok(self.db.read(|t| t.all(q, [seat]))?)
    }

    /// Seats left on `run` now (public: a count, never who).
    pub fn seats_left(&self, run: &str) -> Result<(i64, i64)> {
        let now = self.now();
        self.db.read(|t| {
            let c = config::load(t)?;
            Ok(run::get(t, run).and_then(|r| {
                let cap = tx::capacity(&c, self.crew.as_ref(), &r);
                Ok(((cap - tx::taken(t, run, now)?).max(0), cap))
            }))
        })?
    }

    /// (guardian, kind, detail) notices for `key` (a run or template id), oldest first.
    pub fn notices(&self, key: &str) -> Result<Vec<(String, String, String)>> {
        let q = "SELECT guardian, kind, detail FROM runs_notices WHERE run_id = ?1 ORDER BY id";
        Ok(self.db.read(|t| t.all(q, [key]))?)
    }
}
