//! Text helpers for `lilith export support`: the PII scrub and the `--since` date parser.

use serde_json::Value;

/// Replace every word holding `@` or an IPv4 address, in every string, with `[redacted]`.
pub fn scrub(v: &mut Value) {
    match v {
        Value::String(s) if s.split_whitespace().any(pii) => {
            let words: Vec<&str> = s
                .split_whitespace()
                .map(|w| if pii(w) { "[redacted]" } else { w })
                .collect();
            *s = words.join(" ");
        }
        Value::Array(a) => a.iter_mut().for_each(scrub),
        Value::Object(o) => o.values_mut().for_each(scrub),
        _ => {}
    }
}

fn pii(w: &str) -> bool {
    w.contains('@')
        || w.split(|c: char| !c.is_ascii_digit() && c != '.').any(|t| {
            let p: Vec<&str> = t.split('.').collect();
            p.len() == 4 && p.iter().all(|x| !x.is_empty() && x.len() <= 3)
        })
}

/// `YYYY-MM-DD[THH:MM[:SS]][Z]` (UTC) as unix milliseconds.
pub fn iso_ms(s: &str) -> Option<i64> {
    let s = s.strip_suffix('Z').unwrap_or(s);
    let (date, time) = s.split_once('T').unwrap_or((s, "00:00"));
    let d: Vec<i64> = date
        .split('-')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let t: Vec<i64> = time
        .split(':')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    let [y, m, dd] = d[..] else { return None };
    if !(2..=3).contains(&t.len())
        || !(1..=12).contains(&m)
        || !(1..=31).contains(&dd)
        || t[0] > 23
        || t[1] > 59
        || t.get(2).is_some_and(|x| *x > 59)
    {
        return None;
    }
    let (yy, mm) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = yy.div_euclid(400);
    let doe = yy - era * 400;
    let days =
        era * 146_097 + doe * 365 + doe / 4 - doe / 100 + (153 * mm + 2) / 5 + dd - 1 - 719_468;
    Some(((days * 24 + t[0]) * 60 + t[1]) * 60_000 + t.get(2).unwrap_or(&0) * 1000)
}
