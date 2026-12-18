//! Time zones (BK-01): store UTC, carry the venue zone, show venue time and viewer time.
//!
//! - A local wall time becomes UTC in the venue zone: a time the clocks skip is refused
//!   ([`EngineError::Gap`]), a time that happens twice (fall back) takes the first.
//! - [`show`] prints the venue time and, only when the viewer's clock differs at that
//!   instant, the viewer's time too ("8:00 PM PST" · "11:00 PM EST your time").

use jiff::civil::DateTime;
use jiff::tz::{AmbiguousOffset, TimeZone};
use jiff::{Timestamp, Zoned};

use super::{EngineError, Result};

/// The venue zone by IANA name ("America/Los_Angeles"). "UTC" is a zone too.
pub fn zone(name: &str) -> Result<TimeZone> {
    TimeZone::get(name.trim()).map_err(|_| EngineError::Zone(name.to_string()))
}

fn ts(ms: i64) -> Result<Timestamp> {
    Timestamp::from_millisecond(ms).map_err(|_| EngineError::Invalid(format!("bad time {ms}")))
}

/// The instant `ms` as a wall clock in `tz`.
pub fn at(ms: i64, tz: &TimeZone) -> Result<Zoned> {
    Ok(ts(ms)?.to_zoned(tz.clone()))
}

/// The local wall time of `ms` in `tz`.
pub fn local(ms: i64, tz: &TimeZone) -> Result<DateTime> {
    Ok(at(ms, tz)?.datetime())
}

/// UTC ms of a venue wall time. Skipped times are refused; repeated times take the first.
pub fn to_utc(dt: DateTime, tz: &TimeZone) -> Result<i64> {
    let amb = tz.to_ambiguous_timestamp(dt);
    let t = match amb.offset() {
        AmbiguousOffset::Gap { .. } => {
            return Err(EngineError::Gap {
                local: dt.to_string(),
                zone: tz.iana_name().unwrap_or("?").to_string(),
            })
        }
        _ => amb.earlier(),
    };
    Ok(t.map_err(|e| EngineError::Invalid(e.to_string()))?
        .as_millisecond())
}

/// Parse "2026-03-08T02:30" (venue wall time) and convert with [`to_utc`].
pub fn parse_local(s: &str, tz: &TimeZone) -> Result<i64> {
    let dt: DateTime = s
        .trim()
        .parse()
        .map_err(|_| EngineError::Invalid(format!("bad local time {s}")))?;
    to_utc(dt, tz)
}

/// What a person reads: the venue time always, their own time only when it differs.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Shown {
    pub venue: String,
    pub viewer: Option<String>,
}

const FMT: &str = "%a %-d %b %Y, %-I:%M %p %Z";

/// Format `ms` for a venue in `venue` seen by someone in `viewer`.
pub fn show(ms: i64, venue: &TimeZone, viewer: &TimeZone) -> Result<Shown> {
    let v = at(ms, venue)?;
    let w = at(ms, viewer)?;
    let viewer = (v.offset() != w.offset()).then(|| w.strftime(FMT).to_string());
    Ok(Shown {
        venue: v.strftime(FMT).to_string(),
        viewer,
    })
}

/// Length of a venue-local day in hours (23 or 25 on a switch day, else 24).
pub fn day_hours(date: jiff::civil::Date, tz: &TimeZone) -> Result<i64> {
    let a = date
        .to_zoned(tz.clone())
        .map_err(|e| EngineError::Invalid(e.to_string()))?;
    let b = a
        .tomorrow()
        .map_err(|e| EngineError::Invalid(e.to_string()))?;
    Ok((b.timestamp().as_second() - a.timestamp().as_second()) / 3600)
}
