//! ICS time values for the import parser: DATE / DATE-TIME (UTC, TZID or floating)
//! and DURATION. Unreadable input is `None`, never a panic.

use jiff::civil::{Date, DateTime};
use jiff::tz::TimeZone;

pub(crate) const DAY_MS: i64 = 86_400_000;

/// A DATE or DATE-TIME value as (UTC ms, is all-day).
pub(crate) fn when(value: &str, params: &[&str], tz: &TimeZone) -> Option<(i64, bool)> {
    let v = value.trim();
    let num = |a: usize, b: usize| v.get(a..b)?.parse::<i16>().ok();
    let date = Date::new(num(0, 4)?, num(4, 6)? as i8, num(6, 8)? as i8).ok()?;
    let zone = params
        .iter()
        .filter_map(|p| p.split_once('='))
        .find(|(k, _)| k.eq_ignore_ascii_case("TZID"))
        .map(|(_, n)| n.trim_matches('"'))
        .and_then(|n| TimeZone::get(n).ok())
        .unwrap_or_else(|| tz.clone());
    if v.len() == 8 {
        let z = date.to_zoned(zone).ok()?;
        return Some((z.timestamp().as_millisecond(), true));
    }
    if v.as_bytes().get(8) != Some(&b'T') {
        return None;
    }
    let (h, m, s) = (num(9, 11)?, num(11, 13)?, num(13, 15)?);
    let dt = DateTime::new(
        date.year(),
        date.month(),
        date.day(),
        h as i8,
        m as i8,
        s as i8,
        0,
    )
    .ok()?;
    let zone = if v.ends_with(['Z', 'z']) {
        TimeZone::UTC
    } else {
        zone
    };
    let z = dt.to_zoned(zone).ok()?;
    Some((z.timestamp().as_millisecond(), false))
}

/// `[+]P[nW][nD][T[nH][nM][nS]]` in ms; negative or unreadable = `None`.
pub(crate) fn duration(v: &str) -> Option<i64> {
    let v = v.trim().strip_prefix('+').unwrap_or(v.trim());
    let body = v.strip_prefix('P')?;
    let (mut total, mut num, mut time) = (0i64, String::new(), false);
    for c in body.chars() {
        let unit = match c {
            '0'..='9' => {
                num.push(c);
                continue;
            }
            'T' => {
                time = true;
                continue;
            }
            'W' => 7 * DAY_MS,
            'D' => DAY_MS,
            'H' if time => 3_600_000,
            'M' if time => 60_000,
            'S' if time => 1_000,
            _ => return None,
        };
        let n: i64 = num.parse().ok()?;
        total = total.checked_add(n.checked_mul(unit)?)?;
        num.clear();
    }
    (num.is_empty() && total > 0).then_some(total)
}
