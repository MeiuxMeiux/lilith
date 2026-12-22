//! Request-mode rules from the saved settings (`requests` object), read on every call.
//! Missing or malformed keys keep the default. The owner tz is the top-level `tz`.

use jiff::civil::Date;
use jiff::tz::TimeZone;
use serde_json::Value;

use crate::rules::WEEKDAYS;

mod venue; // DS-109 venue zone per request

const MIN_MS: i64 = 60_000;
const HOUR_MS: i64 = 3_600_000;

/// The live request rules.
#[derive(Debug, Clone, PartialEq)]
pub struct ReqRules {
    /// Off = the public request route answers 404 (admin still reads old rows).
    pub enabled: bool,
    pub tz: String,
    pub zone: TimeZone,
    pub lead_ms: i64,
    pub horizon_months: i64,
    pub hold_days: i64,
    pub max_open: i64,
    pub per_hour: i64,
    pub per_day: i64,
    pub buffer_ms: i64,
    pub max_ms: i64,
    /// Shortest booking (0 = none); never above `max_ms`.
    pub min_ms: i64,
    /// Weekdays taken (Monday first).
    pub days: [bool; 7],
    /// Blackout ranges, inclusive owner-local dates.
    pub blackouts: Vec<(Date, Date)>,
    /// Venue zones offered to the requester (valid IANA names, no repeats; DS-109).
    pub zones: Vec<String>,
    /// Tour stops: inclusive venue-local dates and the zone that is the default there.
    pub tour: Vec<(Date, Date, String)>,
}

impl Default for ReqRules {
    fn default() -> Self {
        Self {
            enabled: false,
            tz: "UTC".into(),
            zone: TimeZone::UTC,
            lead_ms: 48 * HOUR_MS,
            horizon_months: 12,
            hold_days: 5,
            max_open: 3,
            per_hour: 3,
            per_day: 1,
            buffer_ms: 0,
            max_ms: 12 * HOUR_MS,
            min_ms: 0,
            days: [true; 7],
            blackouts: Vec::new(),
            zones: Vec::new(),
            tour: Vec::new(),
        }
    }
}

fn range(s: &str) -> Option<(Date, Date)> {
    let (a, b) = s.split_once("..").unwrap_or((s, s));
    let (a, b) = (
        a.trim().parse::<Date>().ok()?,
        b.trim().parse::<Date>().ok()?,
    );
    (a <= b).then_some((a, b))
}

/// Rules from the saved settings JSON (`None` or garbage = all defaults, off).
pub fn req_rules_from(json: Option<&str>) -> ReqRules {
    let mut r = ReqRules::default();
    let Some(v) = json.and_then(|j| serde_json::from_str::<Value>(j).ok()) else {
        return r;
    };
    let tz = v.get("tz").and_then(Value::as_str);
    if let Some((n, z)) = tz.and_then(|n| Some((n, TimeZone::get(n).ok()?))) {
        (r.tz, r.zone) = (n.into(), z);
    }
    let Some(q) = v.get("requests").filter(|q| q.is_object()) else {
        return r;
    };
    r.enabled = q.get("enabled").and_then(Value::as_bool).unwrap_or(false);
    let int = |k: &str, lo: i64, hi: i64, d: i64| {
        q.get(k)
            .and_then(Value::as_i64)
            .filter(|x| (lo..=hi).contains(x))
            .unwrap_or(d)
    };
    r.lead_ms = int("lead_hours", 0, 8760, 48) * HOUR_MS;
    r.horizon_months = int("horizon_months", 1, 36, 12);
    r.hold_days = int("hold_days", 1, 60, 5);
    r.max_open = int("max_open_per_email", 1, 20, 3);
    r.per_hour = int("per_email_hour", 1, 60, 3);
    r.per_day = int("per_day", 1, 10, 1);
    r.buffer_ms = int("buffer_minutes", 0, 720, 0) * MIN_MS;
    r.max_ms = int("max_hours", 1, 24, 12) * HOUR_MS;
    r.min_ms = (int("min_hours", 0, 24, 0) * HOUR_MS).min(r.max_ms);
    if let Some(d) = q.get("days").and_then(Value::as_str) {
        let on: Vec<&str> = d.split(',').map(str::trim).collect();
        r.days = WEEKDAYS.map(|w| on.contains(&w));
    }
    if let Some(b) = q.get("blackouts").and_then(Value::as_str) {
        r.blackouts = b.split(',').filter_map(range).collect();
    }
    venue::parse(&mut r, q);
    r
}

impl crate::intake::Intake {
    /// The request rules as saved right now (read on every call, never cached).
    pub fn req_rules(&self) -> ReqRules {
        req_rules_from((self.settings)().as_deref())
    }
}
