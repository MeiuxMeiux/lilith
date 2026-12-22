//! Run rows and per-run admin edits (seats override, list price override, open flag).

use lilith_store::{Conn, FromRow, Row};
use serde::Serialize;

use crate::model::{Error, Result};
use crate::Runs;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Run {
    pub id: String,
    pub template: Option<String>,
    pub day: String,
    pub starts_ms: i64,
    pub ends_ms: i64,
    pub tz: String,
    /// Per-run override; `None` = the `seats` setting.
    pub seats: Option<i64>,
    /// Per-run override; `None` = the `list_cents` setting.
    pub list_cents: Option<i64>,
    pub open: bool,
    pub cancelled: bool,
}

pub(crate) const RUN_COLS: &str =
    "id, template_id, day, starts_ms, ends_ms, tz, seats, list_cents, open, cancelled";

impl FromRow for Run {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            template: r.get(1)?,
            day: r.get(2)?,
            starts_ms: r.get(3)?,
            ends_ms: r.get(4)?,
            tz: r.get(5)?,
            seats: r.get(6)?,
            list_cents: r.get(7)?,
            open: r.get::<_, i64>(8)? != 0,
            cancelled: r.get::<_, i64>(9)? != 0,
        })
    }
}

pub(crate) fn get(t: &Conn<'_>, id: &str) -> Result<Run> {
    let q = format!("SELECT {RUN_COLS} FROM runs_items WHERE id = ?1");
    t.opt::<Run>(&q, [id])?.ok_or(Error::Unknown)
}

/// Per-run edits; `None` leaves a field alone. `seats`/`list_cents` of `Some(None)` clear
/// the override back to the setting.
#[derive(Debug, Default, Clone, serde::Deserialize)]
pub struct Edit {
    pub seats: Option<Option<i64>>,
    pub list_cents: Option<Option<i64>>,
    pub open: Option<bool>,
}

impl Runs {
    pub fn run(&self, id: &str) -> Result<Run> {
        self.db.read(|t| Ok(get(t, id)))?
    }

    /// Runs overlapping `[from_ms, to_ms)`, by start.
    pub fn runs(&self, from_ms: i64, to_ms: i64) -> Result<Vec<Run>> {
        let q = format!(
            "SELECT {RUN_COLS} FROM runs_items WHERE starts_ms < ?2 AND ?1 < ends_ms
             ORDER BY starts_ms, id"
        );
        Ok(self.db.read(|t| t.all(&q, (from_ms, to_ms)))?)
    }

    pub fn edit_run(&self, id: &str, e: &Edit) -> Result<Run> {
        let bad = |v: &Option<Option<i64>>| matches!(v, Some(Some(n)) if *n < 0);
        if bad(&e.seats) || bad(&e.list_cents) {
            return Err(Error::Invalid("negative value".into()));
        }
        self.db.write(|t| {
            let was = match get(t, id) {
                Ok(r) => r,
                Err(e) => return Ok(Err(e)),
            };
            if e.open == Some(true) && !was.open {
                if let Err(e) = self.clear(&was.day, was.starts_ms, was.ends_ms) {
                    return Ok(Err(e));
                }
            }
            if let Some(s) = e.seats {
                t.execute("UPDATE runs_items SET seats = ?2 WHERE id = ?1", (id, s))?;
            }
            if let Some(p) = e.list_cents {
                t.execute(
                    "UPDATE runs_items SET list_cents = ?2 WHERE id = ?1",
                    (id, p),
                )?;
            }
            if let Some(o) = e.open {
                t.execute(
                    "UPDATE runs_items SET open = ?2 WHERE id = ?1",
                    (id, o as i64),
                )?;
            }
            Ok(get(t, id))
        })?
    }
}
