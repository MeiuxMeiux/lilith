//! Multi-day bookings (BK-04): rentals and stays. Nights are counted on the venue's
//! calendar, check-in and check-out are venue wall times, so a checkout at 11:00 and the
//! next check-in at 15:00 the same day never overlap.

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use serde::Serialize;

use super::quote::{finish, Quote};
use super::rules::Rules;
use super::zone::to_utc;
use super::{EngineError, Result};

/// A stay: nights and its UTC span (check-in on the first day, check-out on the last).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Stay {
    pub nights: i64,
    pub start_ms: i64,
    pub end_ms: i64,
}

fn time(s: Option<&String>, what: &str) -> Result<Time> {
    s.ok_or_else(|| EngineError::Invalid(format!("no {what}")))?
        .parse()
        .map_err(|_| EngineError::Invalid(format!("bad {what}")))
}

/// The stay from `arrive` to `leave` (venue calendar days).
pub fn stay(r: &Rules, tz: &TimeZone, arrive: Date, leave: Date) -> Result<Stay> {
    let nights = i64::from(
        arrive
            .until(leave)
            .map_err(|e| EngineError::Invalid(e.to_string()))?
            .get_days(),
    );
    if nights < 1 {
        return Err(EngineError::Invalid("at least one night".into()));
    }
    let start_ms = to_utc(arrive.to_datetime(time(r.checkin.as_ref(), "checkin")?), tz)?;
    let end_ms = to_utc(
        leave.to_datetime(time(r.checkout.as_ref(), "checkout")?),
        tz,
    )?;
    Ok(Stay {
        nights,
        start_ms,
        end_ms,
    })
}

/// A stay and its price: nights times the nightly rate.
pub fn rental(r: &Rules, tz: &TimeZone, arrive: Date, leave: Date) -> Result<(Stay, Quote)> {
    let s = stay(r, tz, arrive, leave)?;
    let rate = r
        .rate_cents_per_night
        .ok_or_else(|| EngineError::Invalid("no nightly rate".into()))?;
    let q = finish(r, s.nights, rate)?;
    Ok((s, q))
}
