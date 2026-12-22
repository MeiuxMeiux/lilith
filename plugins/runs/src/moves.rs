//! Move one run (day, start, block length) or bulk-edit a template's future runs. A
//! preview (`apply = false`) writes nothing; applying writes one `runs_notices` row per
//! affected guardian (the notify plugin delivers it, DD-15).

use jiff::civil::Date;
use lilith_store::Conn;
use serde::{Deserialize, Serialize};

use crate::model::{Error, Result, LIVE};
use crate::run::{self, Run};
use crate::sched::instant;
use crate::Runs;

#[derive(Debug, Clone, Default, Deserialize)]
pub struct Move {
    pub day: Option<String>,
    pub start_min: Option<u32>,
    pub block_min: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Report {
    /// (run id, new start, new end).
    pub runs: Vec<(String, i64, i64)>,
    /// Live seats on the affected runs.
    pub seats: i64,
    /// Distinct guardians with a live seat (one notice each).
    pub guardians: Vec<String>,
}

fn local_min(r: &Run) -> Result<u32> {
    let ts = jiff::Timestamp::from_millisecond(r.starts_ms)
        .map_err(|e| Error::Invalid(e.to_string()))?;
    let z = ts.in_tz(&r.tz).map_err(|e| Error::Invalid(e.to_string()))?;
    Ok(z.hour() as u32 * 60 + z.minute() as u32)
}

fn target(r: &Run, m: &Move) -> Result<(String, i64, i64)> {
    let day: Date = m
        .day
        .as_deref()
        .unwrap_or(&r.day)
        .parse()
        .map_err(|_| Error::Invalid("bad day".into()))?;
    let start = instant(day, m.start_min.map_or_else(|| local_min(r), Ok)?, &r.tz)?;
    let block = m
        .block_min
        .map_or(r.ends_ms - r.starts_ms, |b| i64::from(b) * 60_000);
    if !(1_800_000..=86_400_000).contains(&block) {
        return Err(Error::Invalid("block must be 30 min to 24 h".into()));
    }
    Ok((day.to_string(), start, start + block))
}

/// (run id, day, start, end) to write.
type Row = (String, String, i64, i64);

fn plan(t: &Conn<'_>, runs: &[Run], m: &Move) -> Result<(Vec<Row>, Report)> {
    let mut rows = Vec::new();
    let (mut seats, mut guardians) = (0, Vec::<String>::new());
    for r in runs {
        let (day, s, e) = target(r, m)?;
        let q = format!("SELECT guardian FROM runs_seats WHERE run_id = ?1 AND state IN {LIVE}");
        let gs: Vec<(String,)> = t.all(&q, [&r.id])?;
        seats += gs.len() as i64;
        for (g,) in gs {
            if !guardians.contains(&g) {
                guardians.push(g);
            }
        }
        rows.push((r.id.clone(), day, s, e));
    }
    let runs = rows.iter().map(|x| (x.0.clone(), x.2, x.3)).collect();
    Ok((
        rows,
        Report {
            runs,
            seats,
            guardians,
        },
    ))
}

impl Runs {
    /// Move one run.
    pub fn move_run(&self, id: &str, m: &Move, apply: bool) -> Result<Report> {
        self.shift(id, None, m, apply)
    }

    /// Bulk-edit a template's runs starting at or after `from_ms` (not cancelled).
    pub fn bulk_edit(&self, template: &str, from_ms: i64, m: &Move, apply: bool) -> Result<Report> {
        if m.day.is_some() {
            return Err(Error::Invalid(
                "bulk edits change time or length, not day".into(),
            ));
        }
        self.shift(template, Some(from_ms), m, apply)
    }

    fn shift(&self, key: &str, bulk: Option<i64>, m: &Move, apply: bool) -> Result<Report> {
        let now = self.now();
        let work = |t: &Conn<'_>| -> Result<Report> {
            let runs = match bulk {
                None => vec![run::get(t, key)?],
                Some(from) => t.all::<Run>(
                    &format!(
                        "SELECT {} FROM runs_items WHERE template_id = ?1 AND starts_ms >= ?2
                              AND cancelled = 0 ORDER BY starts_ms",
                        run::RUN_COLS
                    ),
                    (key, from),
                )?,
            };
            let (rows, rep) = plan(t, &runs, m)?;
            for (_, day, s, e) in &rows {
                self.clear(day, *s, *e)?;
            }
            if !apply {
                return Ok(rep);
            }
            for (id, day, s, e) in &rows {
                t.execute(
                    "UPDATE runs_items SET day = ?2, starts_ms = ?3, ends_ms = ?4 WHERE id = ?1",
                    (id, day, s, e),
                )?;
            }
            if bulk.is_some() {
                t.execute(
                    "UPDATE runs_templates SET start_min = COALESCE(?2, start_min),
                     block_min = COALESCE(?3, block_min) WHERE id = ?1",
                    (key, m.start_min, m.block_min),
                )?;
            }
            let detail = serde_json::to_string(&rep.runs).unwrap_or_default();
            for g in &rep.guardians {
                t.execute(
                    "INSERT INTO runs_notices (run_id, guardian, kind, detail, at_ms)
                     VALUES (?1, ?2, 'run.moved', ?3, ?4)",
                    (key, g, &detail, now),
                )?;
            }
            Ok(rep)
        };
        if apply {
            self.db.write(|t| crate::model::split(work(t)))?
        } else {
            self.db.read(|t| crate::model::split(work(t)))?
        }
    }
}
