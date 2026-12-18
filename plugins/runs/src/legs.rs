//! Legs (DD-08): the day's headcount points. The shape (`dayof_legs`: id, label, percent
//! of the block) is data, so a 3 h and a 5 h run both get legs at the right times and staff
//! edit them without code; a run may relabel, retime, set `expected` or add a leg. A count is
//! an offline-tolerant write: (client, key) is applied once.

use lilith_store::Conn;
use serde::{Deserialize, Serialize};

pub use crate::menu::Op;
use crate::menu::{conf, find, ok_id, once};
use crate::model::{split, Error, Result};
use crate::run::Run;
use crate::Runs;

/// A leg shape: `pct` of the run's block from its start (0 = start, 100 = end).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shape {
    pub id: String,
    pub label: String,
    pub pct: i64,
}

/// A leg as the day-of panel reads it (ui/admin/dayof/src/api.js).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Leg {
    pub id: String,
    pub label: String,
    pub at: i64,
    pub expected: i64,
    pub counted: i64,
}

fn leg(id: String, label: String, at: i64, expected: i64) -> Leg {
    Leg {
        id,
        label,
        at,
        expected,
        counted: 0,
    }
}

/// `pct` of `r`'s block, as an instant.
pub(crate) fn at_pct(r: &Run, pct: i64) -> i64 {
    r.starts_ms + (r.ends_ms - r.starts_ms) * pct.clamp(0, 100) / 100
}

pub(crate) fn legs_in(t: &Conn<'_>, r: &Run) -> lilith_store::Result<Vec<Leg>> {
    let (seated,): (i64,) = t.one(
        "SELECT COUNT(*) FROM runs_seats WHERE run_id = ?1 AND state = 'confirmed'",
        [&r.id],
    )?;
    let shape = conf::<Vec<Shape>>(t, "dayof_legs")?.unwrap_or_default();
    let mut legs: Vec<Leg> = shape
        .into_iter()
        .map(|s| leg(s.id, s.label, at_pct(r, s.pct), seated))
        .collect();
    type Over = (String, Option<String>, Option<i64>, String);
    let q =
        "SELECT leg, label, at_ms, json_array(expected, counted) FROM runs_legs WHERE run_id = ?1";
    for (id, label, at, ec) in t.all::<Over>(q, [&r.id])? {
        let i = legs.iter().position(|x| x.id == id).unwrap_or_else(|| {
            legs.push(leg(id.clone(), id.clone(), r.starts_ms, seated));
            legs.len() - 1
        });
        let (exp, cnt): (Option<i64>, Option<i64>) = serde_json::from_str(&ec).unwrap_or_default();
        let l = &mut legs[i];
        l.label = label.unwrap_or(std::mem::take(&mut l.label));
        l.at = at.unwrap_or(l.at);
        (l.expected, l.counted) = (exp.unwrap_or(seated), cnt.unwrap_or(0));
    }
    legs.sort_by_key(|l| l.at);
    Ok(legs)
}

/// A per-run leg edit; `None` keeps the current value.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct LegEdit {
    pub label: Option<String>,
    pub at: Option<i64>,
    pub expected: Option<i64>,
}

impl Runs {
    /// The run's legs with expected and counted heads.
    pub fn legs(&self, run: &str) -> Result<Vec<Leg>> {
        self.db.read(|t| match find(t, run)? {
            Some(r) => Ok(Ok(legs_in(t, &r)?)),
            None => split(Err(Error::Unknown)),
        })?
    }

    /// Relabel, retime, set `expected` on, or add a leg to one run.
    pub fn edit_leg(&self, run: &str, leg: &str, e: &LegEdit, by: &str) -> Result<Vec<Leg>> {
        if !ok_id(leg) || e.expected.is_some_and(|n| n < 0) {
            return Err(Error::Invalid("leg id or expected".into()));
        }
        let now = self.now();
        self.db.write(|t| {
            let Some(r) = find(t, run)? else {
                return split(Err(Error::Unknown));
            };
            let label = e.label.as_deref().map(str::trim).filter(|s| !s.is_empty());
            t.execute(
                "INSERT INTO runs_legs (run_id, leg, label, at_ms, expected, by_user, at_upd)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT (run_id, leg) DO UPDATE SET
                 label = COALESCE(?3, label), at_ms = COALESCE(?4, at_ms),
                 expected = COALESCE(?5, expected), by_user = ?6, at_upd = ?7",
                (run, leg, label, e.at, e.expected, by, now),
            )?;
            Ok(Ok(legs_in(t, &r)?))
        })?
    }

    /// Record a headcount. `Ok(false)` = a replayed key (already applied).
    pub fn count_leg(&self, run: &str, leg: &str, counted: i64, by: &str, op: &Op) -> Result<bool> {
        if !(0..=10_000).contains(&counted) {
            return Err(Error::Invalid("counted".into()));
        }
        let now = self.now();
        self.db.write(|t| {
            let Some(r) = find(t, run)? else {
                return split(Err(Error::Unknown));
            };
            if !legs_in(t, &r)?.iter().any(|l| l.id == leg) {
                return split(Err(Error::Unknown));
            }
            match once(t, op, run, "count", now) {
                Ok(true) => {}
                Ok(false) => return Ok(Ok(false)),
                Err(e) => return split(Err(e)),
            }
            t.execute(
                "INSERT INTO runs_leg_counts (run_id, leg, counted, by_user, at_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
                (run, leg, counted, by, now),
            )?;
            t.execute(
                "INSERT INTO runs_legs (run_id, leg, counted, by_user, at_upd) VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (run_id, leg) DO UPDATE SET counted = ?3, by_user = ?4, at_upd = ?5",
                (run, leg, counted, by, now),
            )?;
            Ok(Ok(true))
        })?
    }
}
