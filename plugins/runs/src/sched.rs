//! Schedule templates: any weekday set, start time, block length (default from settings,
//! 4 h seeded), date range and skip dates, in a named zone. Generated runs start closed;
//! regenerating is idempotent (one run per template per start).

use jiff::civil::{Date, Time};
use lilith_store::{Conn, Ulid};
use serde::Deserialize;

use crate::model::{Error, Result};

/// The longest range one generate call walks.
pub(crate) const MAX_DAYS: i64 = 400;

#[derive(Debug, Clone, Deserialize)]
pub struct Template {
    pub name: String,
    /// 0 = Sunday .. 6 = Saturday.
    pub weekdays: Vec<u8>,
    /// Minutes after local midnight.
    pub start_min: u32,
    /// `None` = the `block_minutes` setting.
    pub block_min: Option<u32>,
    pub from_day: String,
    pub to_day: String,
    #[serde(default)]
    pub skip: Vec<String>,
    pub tz: String,
    #[serde(default)]
    pub active: bool,
}

pub(crate) fn date(s: &str) -> Result<Date> {
    s.parse::<Date>()
        .map_err(|_| Error::Invalid(format!("bad date {s}")))
}

/// UTC ms of `start_min` on local `day` in `tz`.
pub(crate) fn instant(day: Date, start_min: u32, tz: &str) -> Result<i64> {
    if start_min >= 24 * 60 {
        return Err(Error::Invalid("start must be within the day".into()));
    }
    let time = Time::new((start_min / 60) as i8, (start_min % 60) as i8, 0, 0)
        .map_err(|e| Error::Invalid(e.to_string()))?;
    let z = day
        .to_datetime(time)
        .in_tz(tz)
        .map_err(|e| Error::Invalid(format!("zone: {e}")))?;
    Ok(z.timestamp().as_millisecond())
}

pub(crate) fn check_block(b: u32) -> Result<i64> {
    if !(30..=24 * 60).contains(&b) {
        return Err(Error::Invalid("block must be 30 min to 24 h".into()));
    }
    Ok(i64::from(b) * 60_000)
}

pub(crate) fn insert_run(
    t: &Conn<'_>,
    tpl: Option<&str>,
    day: Date,
    (starts, ends): (i64, i64),
    tz: &str,
    now: i64,
) -> lilith_store::Result<Option<String>> {
    let id = Ulid::new().to_string();
    let n = t.execute(
        "INSERT OR IGNORE INTO runs_items (id, template_id, day, starts_ms, ends_ms, tz, created_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        (&id, tpl, day.to_string(), starts, ends, tz, now),
    )?;
    Ok((n == 1).then_some(id))
}
