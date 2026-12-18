//! Recurring series (BK-05): weekly, every other week or monthly from a first venue wall
//! time, by count or until a date. Each occurrence keeps the wall time across DST.
//! A blocked date, a busy span, a skipped hour or a missing month day (the 31st) is
//! reported as skipped and still counts toward `count`; nothing is silently moved.

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;
use jiff::ToSpan;
use serde::{Deserialize, Serialize};

use super::slots::overlaps;
use super::zone::to_utc;
use super::{EngineError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Freq {
    Weekly,
    Biweekly,
    Monthly,
}

/// A series as asked: first venue wall time, how often, and how many or until when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Series {
    pub first: DateTime,
    pub freq: Freq,
    pub count: Option<u32>,
    pub until: Option<Date>,
}

/// One kept occurrence (n is 1-based across the whole series).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Occurrence {
    pub n: u32,
    pub start_ms: i64,
    pub end_ms: i64,
}

/// Kept occurrences and skipped dates with the reason.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Expanded {
    pub kept: Vec<Occurrence>,
    pub skipped: Vec<(String, &'static str)>,
}

fn nth(s: &Series, i: i32) -> Option<DateTime> {
    let span = match s.freq {
        Freq::Weekly => (i * 7).days(),
        Freq::Biweekly => (i * 14).days(),
        Freq::Monthly => i.months(),
    };
    let dt = s.first.checked_add(span).ok()?;
    // Monthly from the 31st clamps to the 30th: that is a missing day, not a move.
    (s.freq != Freq::Monthly || dt.day() == s.first.day()).then_some(dt)
}

/// Expand `s` for `slot_min` minutes, at most `max` occurrences.
pub fn expand(
    s: &Series,
    tz: &TimeZone,
    slot_min: u32,
    max: u32,
    blocked: &dyn Fn(Date) -> bool,
    busy: &[(i64, i64)],
) -> Result<Expanded> {
    let n = match (s.count, s.until) {
        (Some(c), _) => c,
        (None, Some(_)) => max,
        (None, None) => return Err(EngineError::Invalid("series needs count or until".into())),
    };
    if n == 0 || n > max {
        return Err(EngineError::Invalid(format!("1 to {max} occurrences")));
    }
    let len = i64::from(slot_min) * 60_000;
    let mut out = Expanded::default();
    for i in 0..n {
        let k = i32::try_from(i).map_err(|_| EngineError::Invalid("count".into()))?;
        let Some(dt) = nth(s, k) else {
            out.skipped
                .push((format!("occurrence {}", i + 1), "no such day"));
            continue;
        };
        if s.until.is_some_and(|u| dt.date() > u) {
            break;
        }
        let day = dt.date().to_string();
        if blocked(dt.date()) {
            out.skipped.push((day, "blocked"));
            continue;
        }
        let Ok(start_ms) = to_utc(dt, tz) else {
            out.skipped.push((day, "clocks skip that hour"));
            continue;
        };
        let span = (start_ms, start_ms + len);
        if busy.iter().any(|&b| overlaps(span, b)) {
            out.skipped.push((day, "busy"));
            continue;
        }
        out.kept.push(Occurrence {
            n: i + 1,
            start_ms,
            end_ms: span.1,
        });
    }
    Ok(out)
}
