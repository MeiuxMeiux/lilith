//! Is a slot bookable under the rules (lead time, blocked date, working hours)? The day
//! cap and overlap need the database and are checked in the booking transaction.

use jiff::Timestamp;

use crate::error::{IntakeError, Result};
use crate::rules::Rules;

/// A slot that passed the rules: `[start_ms, end_ms)` UTC on owner-local `day`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Slot {
    pub start_ms: i64,
    pub end_ms: i64,
    /// Owner-local date, `YYYY-MM-DD`.
    pub day: String,
}

fn at(ms: i64) -> Result<Timestamp> {
    Timestamp::from_millisecond(ms).map_err(|_| IntakeError::Invalid(format!("bad time {ms}")))
}

/// Check `start_ms` against `r` at `now_ms`. Order: lead time, blocked date, hours.
pub fn check(r: &Rules, now_ms: i64, start_ms: i64) -> Result<Slot> {
    let earliest_ms = now_ms.saturating_add(r.lead_ms);
    if start_ms < earliest_ms {
        return Err(IntakeError::TooSoon { earliest_ms });
    }
    let end_ms = start_ms
        .checked_add(r.slot_ms)
        .ok_or_else(|| IntakeError::Invalid("slot end overflows".into()))?;
    let start = at(start_ms)?.to_zoned(r.zone.clone());
    let end = at(end_ms)?.to_zoned(r.zone.clone());
    let date = start.date();
    if r.blocked.contains(&date) {
        return Err(IntakeError::Blocked {
            date: date.to_string(),
        });
    }
    let wd = usize::try_from(date.weekday().to_monday_zero_offset()).unwrap_or(0);
    let Some((open, close)) = r.hours.get(wd).copied().flatten() else {
        return Err(IntakeError::OutsideHours);
    };
    // The slot must start and end on the same local date, inside [open, close].
    if end.date() != date || start.time() < open || end.time() > close {
        return Err(IntakeError::OutsideHours);
    }
    Ok(Slot {
        start_ms,
        end_ms,
        day: date.to_string(),
    })
}
