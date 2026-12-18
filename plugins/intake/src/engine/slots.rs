//! Timed appointments (BK-04): walk the venue's wall clock from opening to closing in
//! steps of slot + buffer. A slot in a skipped hour (spring forward) is left out; the
//! repeated hour (fall back) is walked once, so it is never offered twice.

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;

use super::zone::to_utc;
use super::{EngineError, Result};

const MIN_MS: i64 = 60_000;

/// Half-open overlap of `[a0, a1)` and `[b0, b1)`.
pub fn overlaps(a: (i64, i64), b: (i64, i64)) -> bool {
    a.0 < b.1 && b.0 < a.1
}

/// One day's opening hours in venue wall time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hours {
    pub open: Time,
    pub close: Time,
}

/// Free `(start_ms, end_ms)` slots on `date`. A slot needs `buffer_min` clear after it
/// and before it from every busy span.
pub fn day_slots(
    date: Date,
    tz: &TimeZone,
    h: Hours,
    slot_min: u32,
    buffer_min: u32,
    busy: &[(i64, i64)],
) -> Result<Vec<(i64, i64)>> {
    if slot_min == 0 || h.close <= h.open {
        return Err(EngineError::Invalid("slot length and hours".into()));
    }
    let slot = i64::from(slot_min) * MIN_MS;
    let buf = i64::from(buffer_min) * MIN_MS;
    let close = to_utc(date.to_datetime(h.close), tz).or_else(|_| {
        // Closing inside a skipped hour: close at the hour after it.
        to_utc(
            date.to_datetime(h.close.saturating_add(jiff::SignedDuration::from_hours(1))),
            tz,
        )
    })?;
    let step = jiff::SignedDuration::from_mins(i64::from(slot_min + buffer_min));
    let mut wall = date.to_datetime(h.open);
    let mut out = Vec::new();
    let mut last_start = i64::MIN;
    while wall.date() == date && wall.time() < h.close {
        if let Ok(start) = to_utc(wall, tz) {
            let end = start + slot;
            let padded = (start - buf, end + buf);
            if end <= close && start > last_start && !busy.iter().any(|&b| overlaps(padded, b)) {
                out.push((start, end));
                last_start = start;
            }
        }
        wall = wall
            .checked_add(step)
            .map_err(|e| EngineError::Invalid(e.to_string()))?;
    }
    Ok(out)
}
