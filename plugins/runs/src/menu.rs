//! Per-run menu and the day's timing helpers (DD-08). Menu items and the pickup reminder
//! sit at a percent of the run's block, so a 3 h and a 5 h run both scale (addendum §2).
//! The global shape is `dayof_menu`; a run may override it (append-only, latest wins).
//! Also the replay-safe write key ([`Op`], [`once`]) every day-of write uses.

use lilith_store::Conn;
use lilith_store::Result as SResult;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::legs::{at_pct, Shape};
use crate::model::{split, Error, Result};
use crate::run::{self, Run};
use crate::Runs;

/// A replay-safe write: the panel's device id and a per-write key.
#[derive(Debug, Clone, Deserialize)]
pub struct Op {
    pub client: String,
    pub key: String,
}

pub(crate) fn ok_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Claim (client, key) for this write. `false` = already applied (answer, do not redo).
pub(crate) fn once(t: &Conn<'_>, op: &Op, run: &str, kind: &str, now: i64) -> Result<bool> {
    if !ok_id(&op.client) || !ok_id(&op.key) {
        return Err(Error::Invalid("client and key: 1-64 id chars".into()));
    }
    let n = t.execute(
        "INSERT OR IGNORE INTO runs_day_ops (client, key, run_id, op, at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        (&op.client, &op.key, run, kind, now),
    )?;
    Ok(n == 1)
}

/// A config value as JSON (the day-of shapes).
pub(crate) fn conf<T: DeserializeOwned>(t: &Conn<'_>, key: &str) -> SResult<Option<T>> {
    let v: Option<(String,)> = t.opt("SELECT value FROM runs_config WHERE key = ?1", [key])?;
    Ok(v.and_then(|(s,)| serde_json::from_str(&s).ok()))
}

/// The run, `None` if unknown (a store error still rolls back).
pub(crate) fn find(t: &Conn<'_>, id: &str) -> SResult<Option<Run>> {
    match run::get(t, id) {
        Ok(r) => Ok(Some(r)),
        Err(Error::Store(e)) => Err(e),
        Err(_) => Ok(None),
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Item {
    pub label: String,
    pub pct: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Menu {
    /// (label, instant).
    pub items: Vec<(String, i64)>,
    pub notes: String,
    /// When the pickup reminder goes out.
    pub reminder: i64,
}

fn valid(items: &[Item]) -> Result<String> {
    let bad =
        |i: &Item| i.label.trim().is_empty() || i.label.len() > 80 || !(0..=100).contains(&i.pct);
    if items.len() > 20 || items.iter().any(bad) {
        return Err(Error::Invalid("1-20 items, label, pct 0-100".into()));
    }
    serde_json::to_string(items).map_err(|e| Error::Invalid(e.to_string()))
}

impl Runs {
    /// The run's menu (its override, else the global shape) and reminder time.
    pub fn menu(&self, run_id: &str) -> Result<Menu> {
        self.db.read(|t| {
            let Some(r) = find(t, run_id)? else {
                return split(Err(Error::Unknown));
            };
            let own: Option<(String, String)> = t.opt(
                "SELECT items, notes FROM runs_menu WHERE run_id = ?1 ORDER BY id DESC LIMIT 1",
                [run_id],
            )?;
            let (items, notes) = match own {
                Some((i, n)) => (serde_json::from_str(&i).unwrap_or_default(), n),
                None => (
                    conf::<Vec<Item>>(t, "dayof_menu")?.unwrap_or_default(),
                    String::new(),
                ),
            };
            let pct = conf::<i64>(t, "dayof_reminder_pct")?.unwrap_or(85);
            Ok(Ok(Menu {
                items: items
                    .into_iter()
                    .map(|i: Item| (i.label, at_pct(&r, i.pct)))
                    .collect(),
                notes,
                reminder: at_pct(&r, pct),
            }))
        })?
    }

    /// Override one run's menu (history kept).
    pub fn set_menu(&self, run_id: &str, items: &[Item], notes: &str, by: &str) -> Result<Menu> {
        let v = valid(items)?;
        if notes.len() > 2000 {
            return Err(Error::Invalid("notes up to 2000".into()));
        }
        let now = self.now();
        self.db.write(|t| match find(t, run_id)? {
            Some(_) => Ok(Ok(t.execute(
                "INSERT INTO runs_menu (run_id, items, notes, by_user, at_ms) VALUES (?1, ?2, ?3, ?4, ?5)",
                (run_id, &v, notes.trim(), by, now),
            )?)),
            None => split(Err(Error::Unknown)),
        })??;
        self.menu(run_id)
    }

    /// Replace the global menu shape (no code change needed).
    pub fn set_menu_shape(&self, items: &[Item]) -> Result<()> {
        let v = valid(items)?;
        self.put_conf("dayof_menu", v)
    }

    /// Replace the leg shape every run uses (no code change needed).
    pub fn set_leg_shape(&self, legs: &[Shape]) -> Result<()> {
        let bad = legs
            .iter()
            .any(|l| !ok_id(&l.id) || l.label.trim().is_empty() || !(0..=100).contains(&l.pct));
        if legs.is_empty() || legs.len() > 12 || bad {
            return Err(Error::Invalid("1-12 legs, id, label, pct 0-100".into()));
        }
        let v = serde_json::to_string(legs).map_err(|e| Error::Invalid(e.to_string()))?;
        self.put_conf("dayof_legs", v)
    }

    fn put_conf(&self, key: &str, v: String) -> Result<()> {
        let q = "UPDATE runs_config SET value = ?2 WHERE key = ?1";
        Ok(self.db.write(|t| t.execute(q, (key, v))).map(|_| ())?)
    }
}
