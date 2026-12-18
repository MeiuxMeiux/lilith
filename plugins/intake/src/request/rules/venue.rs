//! DS-109: the venue zone of one request. `requests.zones` (CSV of IANA names) is offered
//! to the requester; `requests.tour` (`YYYY-MM-DD..YYYY-MM-DD=Zone`, comma list, a single
//! date allowed) makes a zone the default on those venue-local dates. A request may use
//! an offered zone, the owner tz, or the tour zone for its date; anything else is refused.
//! Bad names and bad stops are dropped when the settings are read.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde_json::{json, Value};

use super::{range, ReqRules};
use crate::error::{IntakeError, Result};

fn zone(n: &str) -> Option<TimeZone> {
    let n = n.trim();
    let plain = !n.is_empty() && n.len() <= 64 && !n.contains("..") && !n.starts_with('/');
    plain.then(|| TimeZone::get(n).ok()).flatten()
}

fn refused(n: &str) -> IntakeError {
    IntakeError::Invalid(format!("zone: {n:?} is not offered"))
}

/// Read `zones` and `tour` from the `requests` object.
pub(super) fn parse(r: &mut ReqRules, q: &Value) {
    let s = |k: &str| q.get(k).and_then(Value::as_str).unwrap_or("");
    for n in s("zones").split(',').map(str::trim) {
        if zone(n).is_some() && !r.zones.iter().any(|z| z == n) {
            r.zones.push(n.into());
        }
    }
    let stop = |p: &str| {
        let (d, z) = p.split_once('=')?;
        let (a, b) = range(d)?;
        zone(z).map(|_| (a, b, z.trim().to_string()))
    };
    r.tour = s("tour").split(',').filter_map(stop).collect();
}

impl ReqRules {
    /// The default zone on a venue-local date: its tour stop, else the owner tz.
    pub fn zone_on(&self, d: Date) -> &str {
        let at = self.tour.iter().find(|t| t.0 <= d && d <= t.1);
        at.map_or(self.tz.as_str(), |t| t.2.as_str())
    }

    fn offered(&self, n: &str, d: Date) -> bool {
        n == self.tz || self.zones.iter().any(|z| z == n) || self.zone_on(d) == n
    }

    /// These rules read in the venue zone `asked` (empty = [`Self::zone_on`]) for the
    /// venue-local date `d`: `tz`/`zone` replaced, so the span check, weekday, blackout
    /// and stored `tz` all follow the venue.
    pub fn at_venue(&self, asked: &str, d: Date) -> Result<ReqRules> {
        let n = match asked.trim() {
            "" => self.zone_on(d),
            n => n,
        };
        let z = zone(n).filter(|_| self.offered(n, d));
        let z = z.ok_or_else(|| refused(n))?;
        let tz = n.to_string();
        Ok(ReqRules {
            tz,
            zone: z,
            ..self.clone()
        })
    }

    /// The rules for a request starting at `start_ms` in zone `asked` (empty = the tour
    /// stop for its owner-local date, else the owner tz).
    pub fn for_request(&self, asked: &str, start_ms: i64) -> Result<ReqRules> {
        let d = match asked.trim() {
            "" => self.day_of(start_ms)?,
            n => {
                let z = zone(n).ok_or_else(|| refused(n))?;
                ReqRules {
                    zone: z,
                    ..self.clone()
                }
                .day_of(start_ms)?
            }
        };
        self.at_venue(asked, d)
    }

    /// A typed `date` + `start` + `end` read in the venue zone -> `(zone, start_ms,
    /// end_ms)`; an end at or before the start is the next day.
    pub fn typed_span(
        &self,
        asked: &str,
        date: &str,
        start: &str,
        end: &str,
    ) -> Result<(String, i64, i64)> {
        let bad = || IntakeError::Invalid("date or times".into());
        let d: Date = date.trim().parse().map_err(|_| bad())?;
        let v = self.at_venue(asked, d)?;
        let (a, b) = crate::request::form::span_ms(&v, date, start, end).ok_or_else(bad)?;
        Ok((v.tz, a, b))
    }

    /// `{zones: [owner tz, offered...], tour: [{from, to, zone}]}` for the public grid.
    pub fn venue_json(&self) -> Value {
        let mut zones = vec![self.tz.clone()];
        zones.extend(self.zones.iter().filter(|z| **z != self.tz).cloned());
        let stop = |(a, b, z): &(Date, Date, String)| json!({ "from": a.to_string(), "to": b.to_string(), "zone": z });
        let tour: Vec<Value> = self.tour.iter().map(stop).collect();
        json!({ "zones": zones, "tour": tour })
    }
}
