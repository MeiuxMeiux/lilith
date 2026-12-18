//! Booking rules from the saved settings (settings.schema.json), parsed on every booking
//! so a saved change applies without a restart. Each known key overrides the default;
//! anything missing or malformed keeps the default (a bad tz name keeps UTC).

use jiff::civil::{Date, Time};
use jiff::tz::TimeZone;
use serde_json::Value;

/// Weekday keys in Monday-first order (`hours.<key>_open` / `_close`).
pub const WEEKDAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

/// The live booking rules.
#[derive(Debug, Clone, PartialEq)]
pub struct Rules {
    /// IANA name of the owner's time zone; `zone` is its resolved form.
    pub tz: String,
    pub zone: TimeZone,
    /// Open and close per weekday (Monday first) in owner time; `None` = closed.
    pub hours: [Option<(Time, Time)>; 7],
    /// Owner-local dates nobody may book.
    pub blocked: Vec<Date>,
    pub slot_ms: i64,
    pub lead_ms: i64,
    pub max_per_day: u32,
}

const MIN_MS: i64 = 60_000;
const HOUR_MS: i64 = 3_600_000;

impl Default for Rules {
    /// UTC, Monday to Friday 09:00-17:00, one-hour slots, 24h lead, four a day.
    fn default() -> Self {
        let day = Some((Time::constant(9, 0, 0, 0), Time::constant(17, 0, 0, 0)));
        Rules {
            tz: "UTC".into(),
            zone: TimeZone::UTC,
            hours: [day, day, day, day, day, None, None],
            blocked: Vec::new(),
            slot_ms: 60 * MIN_MS,
            lead_ms: 24 * HOUR_MS,
            max_per_day: 4,
        }
    }
}

/// "HH:MM" to a time of day.
fn hhmm(s: &str) -> Option<Time> {
    let (h, m) = s.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let h: i8 = h.parse().ok()?;
    let m: i8 = m.parse().ok()?;
    Time::new(h, m, 0, 0).ok()
}

/// Rules from the saved settings JSON (`None` or garbage = all defaults).
pub fn rules_from(json: Option<&str>) -> Rules {
    let mut r = Rules::default();
    let Some(v) = json.and_then(|j| serde_json::from_str::<Value>(j).ok()) else {
        return r;
    };
    if let Some(name) = v.get("tz").and_then(Value::as_str) {
        if let Ok(zone) = TimeZone::get(name) {
            r.tz = name.into();
            r.zone = zone;
        }
    }
    let int = |k: &str, lo: i64, hi: i64| {
        v.get(k)
            .and_then(Value::as_i64)
            .filter(|x| (lo..=hi).contains(x))
    };
    if let Some(m) = int("slot_minutes", 15, 480) {
        r.slot_ms = m * MIN_MS;
    }
    if let Some(h) = int("lead_hours", 0, 2160) {
        r.lead_ms = h * HOUR_MS;
    }
    if let Some(n) = int("max_per_day", 1, 48) {
        r.max_per_day = u32::try_from(n).unwrap_or(r.max_per_day);
    }
    if let Some(list) = v.get("blocked").and_then(Value::as_str) {
        r.blocked = list
            .split(',')
            .filter_map(|d| d.trim().parse::<Date>().ok())
            .collect();
    }
    if let Some(h) = v.get("hours").filter(|h| h.is_object()) {
        for (i, day) in WEEKDAYS.iter().enumerate() {
            let get = |s: &str| h.get(format!("{day}_{s}")).and_then(Value::as_str);
            match (get("open"), get("close")) {
                (Some(""), _) | (_, Some("")) => r.hours[i] = None,
                (Some(o), Some(c)) => {
                    if let (Some(o), Some(c)) = (hhmm(o), hhmm(c)) {
                        r.hours[i] = (o < c).then_some((o, c));
                    }
                }
                _ => {}
            }
        }
    }
    r
}
