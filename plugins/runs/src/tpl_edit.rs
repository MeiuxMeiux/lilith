//! Template edit: replace a template's fields, then (when active) generate the runs its
//! new dates lack (generation is idempotent per start; moves are `bulk_edit`).

use crate::model::{Error, Result};
use crate::sched::{check_block, date, instant, Template};
use crate::Runs;

impl Runs {
    /// Replace a template's fields; an active template then generates the runs its new
    /// dates lack (existing runs stay: moves are `bulk_edit`). Returns the new run ids.
    pub fn update_template(&self, id: &str, tp: &Template) -> Result<Vec<String>> {
        let (from, to) = (date(&tp.from_day)?, date(&tp.to_day)?);
        if to < from || tp.weekdays.is_empty() || tp.weekdays.iter().any(|d| *d > 6) {
            return Err(Error::Invalid("bad range or weekdays".into()));
        }
        for s in &tp.skip {
            date(s)?;
        }
        instant(from, tp.start_min, &tp.tz)?;
        if let Some(b) = tp.block_min {
            check_block(b)?;
        }
        let days: Vec<String> = tp.weekdays.iter().map(u8::to_string).collect();
        let n = self.db.write(|t| {
            t.execute(
                "UPDATE runs_templates SET name = ?2, weekdays = ?3, start_min = ?4,
                 block_min = COALESCE(?5, block_min), from_day = ?6, to_day = ?7, skip = ?8,
                 tz = ?9, active = ?10 WHERE id = ?1",
                rusqlite::params![
                    id,
                    &tp.name,
                    days.join(","),
                    tp.start_min,
                    tp.block_min,
                    &tp.from_day,
                    &tp.to_day,
                    tp.skip.join(","),
                    &tp.tz,
                    tp.active as i64
                ],
            )
        })?;
        match (n, tp.active) {
            (0, _) => Err(Error::Unknown),
            (_, true) => self.generate(id),
            (_, false) => Ok(Vec::new()),
        }
    }
}
