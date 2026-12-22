//! Template admin and generation: add, switch on/off, generate (idempotent, closed runs).

use lilith_store::{Conn, Ulid};

use crate::model::{Error, Result};
use crate::sched::{check_block, date, insert_run, instant, Template, MAX_DAYS};
use crate::Runs;

impl Runs {
    pub fn add_template(&self, tp: &Template) -> Result<String> {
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
        let id = Ulid::new().to_string();
        let days: Vec<String> = tp.weekdays.iter().map(u8::to_string).collect();
        let now = self.now();
        self.db.write(|t| {
            t.execute(
                "INSERT INTO runs_templates (id, name, weekdays, start_min, block_min, from_day,
                 to_day, skip, tz, active, created_ms)
                 VALUES (?1, ?2, ?3, ?4, COALESCE(?5, (SELECT CAST(value AS INTEGER)
                 FROM runs_config WHERE key = 'block_minutes'), 240), ?6, ?7, ?8, ?9, ?10, ?11)",
                rusqlite::params![
                    &id,
                    &tp.name,
                    days.join(","),
                    tp.start_min,
                    tp.block_min,
                    &tp.from_day,
                    &tp.to_day,
                    tp.skip.join(","),
                    &tp.tz,
                    tp.active as i64,
                    now
                ],
            )
        })?;
        Ok(id)
    }

    pub fn set_template_active(&self, id: &str, on: bool) -> Result<()> {
        let n = self.db.write(|t| {
            t.execute(
                "UPDATE runs_templates SET active = ?2 WHERE id = ?1",
                (id, on as i64),
            )
        })?;
        if n == 0 {
            return Err(Error::Unknown);
        }
        Ok(())
    }

    /// Create the template's runs (closed); returns the new run ids. An off template
    /// generates nothing.
    pub fn generate(&self, id: &str) -> Result<Vec<String>> {
        let now = self.now();
        self.db.write(|t| {
            type Row = (String, i64, i64, String);
            let q = "SELECT weekdays, start_min, block_min, from_day || '|' || to_day || '|' ||
                     skip || '|' || tz || '|' || active FROM runs_templates WHERE id = ?1";
            let Some((wd, start, block, rest)) = t.opt::<Row>(q, [id])? else {
                return Ok(Err(Error::Unknown));
            };
            let f: Vec<&str> = rest.split('|').collect();
            if f[4] != "1" {
                return Ok(Err(Error::Invalid("template is off".into())));
            }
            Ok(self.walk(t, id, &wd, start as u32, block, &f, now))
        })?
    }

    /// Every new date is checked before the first insert: one clash generates nothing.
    #[allow(clippy::too_many_arguments)]
    fn walk(
        &self,
        t: &Conn<'_>,
        id: &str,
        wd: &str,
        start: u32,
        block: i64,
        f: &[&str],
        now: i64,
    ) -> Result<Vec<String>> {
        let (mut d, to) = (date(f[0])?, date(f[1])?);
        let skip: Vec<&str> = f[2].split(',').filter(|s| !s.is_empty()).collect();
        let block_ms = check_block(block as u32)?;
        let mut new = Vec::new();
        for _ in 0..MAX_DAYS {
            if d > to {
                break;
            }
            let w = d.weekday().to_sunday_zero_offset().to_string();
            if wd.split(',').any(|x| x == w) && !skip.contains(&d.to_string().as_str()) {
                let s = instant(d, start, f[3])?;
                let q = "SELECT 1 FROM runs_items WHERE template_id = ?1 AND starts_ms = ?2";
                if t.opt::<(i64,)>(q, (id, s))?.is_none() {
                    self.clear(&d.to_string(), s, s + block_ms)?;
                    new.push((d, s));
                }
            }
            d = d.tomorrow().map_err(|e| Error::Invalid(e.to_string()))?;
        }
        let mut out = Vec::new();
        for (d, s) in new {
            out.extend(insert_run(t, Some(id), d, (s, s + block_ms), f[3], now)?);
        }
        Ok(out)
    }
}
