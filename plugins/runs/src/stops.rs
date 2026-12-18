//! Stops (DD-08): one global default plus a per-run override, append-only (every change
//! is a row; the latest wins, history kept). A change writes one `pickup.change` notice
//! per affected guardian through [`crate::incidents::notify_all`], the same outbox path as a moved run
//! (`runs_notices`, delivered by notify, DD-15). Default change = every future run
//! without an override; per-run change = that run only.

use lilith_store::{Conn, FromRow, Row};
use serde::{Deserialize, Serialize};

use crate::incidents::notify_all;
use crate::model::{split, Error, Result};
use crate::Runs;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stop {
    pub id: i64,
    /// `None` = the global default.
    pub run: Option<String>,
    pub name: String,
    pub address: String,
    /// Minutes before the run start to be at the stop.
    pub at_min: i64,
    pub cleared: bool,
    pub by: String,
    pub at_ms: i64,
}

const COLS: &str = "id, run_id, name, address, at_min, cleared, by_user, at_ms";

impl FromRow for Stop {
    fn from_row(r: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: r.get(0)?,
            run: r.get(1)?,
            name: r.get(2)?,
            address: r.get(3)?,
            at_min: r.get(4)?,
            cleared: r.get::<_, i64>(5)? != 0,
            by: r.get(6)?,
            at_ms: r.get(7)?,
        })
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct StopIn {
    pub name: String,
    #[serde(default)]
    pub address: String,
    #[serde(default)]
    pub at_min: i64,
}

/// What a change reached: the runs it covers and one notice per guardian.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Notified {
    pub runs: Vec<String>,
    pub guardians: Vec<String>,
}

fn latest(t: &Conn<'_>, run: Option<&str>) -> lilith_store::Result<Option<Stop>> {
    let q = format!("SELECT {COLS} FROM runs_stops WHERE run_id IS ?1 ORDER BY id DESC LIMIT 1");
    t.opt::<Stop>(&q, [run])
}

/// The stop in force for `run`: its override, else the default.
pub(crate) fn in_force(t: &Conn<'_>, run: &str) -> lilith_store::Result<Option<Stop>> {
    match latest(t, Some(run))? {
        Some(s) if !s.cleared => Ok(Some(s)),
        _ => latest(t, None),
    }
}

impl Runs {
    /// Change the global default stop: notifies every future run without an override.
    pub fn set_default_stop(&self, by: &str, s: &StopIn) -> Result<Notified> {
        self.put_stop(None, by, s, false)
    }

    /// Override one run's stop, or `None` = back to the default (notifies that run only).
    pub fn set_run_stop(&self, run: &str, by: &str, s: Option<&StopIn>) -> Result<Notified> {
        self.put_stop(Some(run), by, s.unwrap_or(&StopIn::default()), s.is_none())
    }

    /// The stop in force for a run.
    pub fn stop_for(&self, run: &str) -> Result<Option<Stop>> {
        Ok(self.db.read(|t| in_force(t, run))?)
    }

    /// Every change for a run (`None` = the default), newest first.
    pub fn stop_history(&self, run: Option<&str>) -> Result<Vec<Stop>> {
        let q = format!("SELECT {COLS} FROM runs_stops WHERE run_id IS ?1 ORDER BY id DESC");
        Ok(self.db.read(|t| t.all::<Stop>(&q, [run]))?)
    }

    fn put_stop(&self, run: Option<&str>, by: &str, s: &StopIn, clear: bool) -> Result<Notified> {
        let name = s.name.trim();
        let long = name.len() > 120 || s.address.len() > 240 || !(0..=600).contains(&s.at_min);
        if long || (!clear && name.is_empty()) {
            return Err(Error::Invalid(
                "name 1-120, address up to 240, at_min 0-600".into(),
            ));
        }
        let now = self.now();
        self.db.write(|t| {
            let runs: Vec<String> = match run {
                Some(r) if crate::menu::find(t, r)?.is_some() => vec![r.to_string()],
                Some(_) => return split(Err(Error::Unknown)),
                None => t
                    .all::<(String,)>(
                        "SELECT id FROM runs_items WHERE starts_ms > ?1 AND cancelled = 0 ORDER BY starts_ms",
                        [now],
                    )?
                    .into_iter()
                    .map(|x| x.0)
                    .filter(|r| !matches!(latest(t, Some(r)), Ok(Some(s)) if !s.cleared))
                    .collect(),
            };
            t.execute(
                "INSERT INTO runs_stops (run_id, name, address, at_min, cleared, by_user, at_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                (run, name, s.address.trim(), s.at_min, clear as i64, by, now),
            )?;
            let detail = serde_json::json!({ "stop": name, "address": s.address.trim(),
                "at_min": s.at_min, "cleared": clear, "runs": runs }).to_string();
            let guardians = notify_all(t, run.unwrap_or("*"), &runs, "pickup.change", &detail, now)?;
            Ok(Ok(Notified { runs, guardians }))
        })?
    }
}
