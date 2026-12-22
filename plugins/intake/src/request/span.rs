//! The pure span check under [`ReqRules`]: length, lead time, horizon (owner-local
//! months), weekday and blackout. The day cap and overlap need the database.

use jiff::civil::Date;
use jiff::{Timestamp, ToSpan};

use super::rules::ReqRules;
use crate::error::{IntakeError, Result};

fn at(ms: i64) -> Result<Timestamp> {
    Timestamp::from_millisecond(ms).map_err(|_| IntakeError::Invalid(format!("bad time {ms}")))
}

impl ReqRules {
    /// The owner-local date of `ms`.
    pub fn day_of(&self, ms: i64) -> Result<Date> {
        Ok(at(ms)?.to_zoned(self.zone.clone()).date())
    }

    /// Is the date itself open (weekday taken, no blackout)? Lead and horizon aside.
    pub fn date_open(&self, d: Date) -> Result<()> {
        let date = d.to_string();
        if self.blackouts.iter().any(|&(a, b)| a <= d && d <= b) {
            return Err(IntakeError::Blocked { date });
        }
        let wd = usize::try_from(d.weekday().to_monday_zero_offset()).unwrap_or(0);
        if !self.days[wd] {
            return Err(IntakeError::OutsideHours);
        }
        Ok(())
    }

    /// The latest start allowed at `now` (horizon in owner-local months).
    pub fn latest_ms(&self, now: i64) -> Result<i64> {
        let z = at(now)?.to_zoned(self.zone.clone());
        let z = z
            .checked_add(self.horizon_months.months())
            .map_err(|_| IntakeError::Invalid("horizon overflows".into()))?;
        Ok(z.timestamp().as_millisecond())
    }

    /// Check a span at `now`: the dates, then the shortest booking -> its day.
    pub fn check(&self, now: i64, start_ms: i64, end_ms: i64) -> Result<String> {
        let day = self.check_dates(now, start_ms, end_ms)?;
        self.long_enough(start_ms, end_ms)?;
        Ok(day)
    }

    /// Max length, lead time, horizon, weekday, blackout -> its day.
    pub fn check_dates(&self, now: i64, start_ms: i64, end_ms: i64) -> Result<String> {
        if end_ms <= start_ms || end_ms - start_ms > self.max_ms {
            return Err(IntakeError::Invalid(
                "span: end after start, max length".into(),
            ));
        }
        let earliest_ms = now.saturating_add(self.lead_ms);
        if start_ms < earliest_ms {
            return Err(IntakeError::TooSoon { earliest_ms });
        }
        let latest_ms = self.latest_ms(now)?;
        if start_ms > latest_ms {
            return Err(IntakeError::TooFar { latest_ms });
        }
        let d = self.day_of(start_ms)?;
        self.date_open(d)?;
        Ok(d.to_string())
    }
}
