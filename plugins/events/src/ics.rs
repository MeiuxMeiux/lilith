//! iCalendar (RFC 5545) output: one VEVENT per public event. Text is escaped, lines are
//! folded at 75 octets on char boundaries, every line ends in CRLF, times are UTC.

use jiff::Timestamp;

use crate::public::Public;

/// Product id line value.
pub const PRODID: &str = "-//lilith//events//EN";

/// RFC 5545 TEXT escaping (backslash, semicolon, comma, newline).
pub fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            ';' => out.push_str("\\;"),
            ',' => out.push_str("\\,"),
            '\n' => out.push_str("\\n"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

/// One content line, folded (continuation lines start with a space), CRLF-ended.
pub fn fold(line: &str) -> String {
    let (mut out, mut used) = (String::new(), 0);
    for ch in line.chars() {
        if used + ch.len_utf8() > 75 {
            out.push_str("\r\n ");
            used = 1;
        }
        out.push(ch);
        used += ch.len_utf8();
    }
    out.push_str("\r\n");
    out
}

/// UTC date-time `YYYYMMDDTHHMMSSZ`.
pub fn utc(ms: i64) -> String {
    Timestamp::from_millisecond(ms)
        .map(|t| t.strftime("%Y%m%dT%H%M%SZ").to_string())
        .unwrap_or_else(|_| "19700101T000000Z".into())
}

fn vevent(p: &Public, host: &str, stamp: i64) -> String {
    let mut lines = vec![
        "BEGIN:VEVENT".to_string(),
        format!("UID:{}@{}", p.id, esc(host)),
        format!("DTSTAMP:{}", utc(stamp)),
        format!("DTSTART:{}", utc(p.starts_at)),
        format!("DTEND:{}", utc(p.until.max(p.starts_at))),
        format!("SUMMARY:{}", esc(&p.title)),
    ];
    let place: Vec<&str> = p
        .venue
        .iter()
        .flat_map(|v| [v.name.as_str(), v.address.as_str()])
        .chain([p.city.as_str()])
        .filter(|s| !s.is_empty())
        .collect();
    if !place.is_empty() {
        lines.push(format!("LOCATION:{}", esc(&place.join(", "))));
    }
    if !p.ticket_url.is_empty() {
        lines.push(format!("URL:{}", esc(&p.ticket_url)));
    }
    let status = if p.cancelled {
        "CANCELLED"
    } else {
        "CONFIRMED"
    };
    lines.push(format!("STATUS:{status}"));
    lines.push("END:VEVENT".into());
    lines.iter().map(|l| fold(l)).collect()
}

/// A whole calendar over `events`; `host` makes the UIDs globally unique.
pub fn calendar(events: &[Public], host: &str, name: &str) -> String {
    let mut out = String::new();
    for l in [
        "BEGIN:VCALENDAR",
        "VERSION:2.0",
        &format!("PRODID:{PRODID}"),
    ] {
        out.push_str(&fold(l));
    }
    out.push_str(&fold("CALSCALE:GREGORIAN"));
    out.push_str(&fold(&format!("X-WR-CALNAME:{}", esc(name))));
    for p in events {
        out.push_str(&vevent(p, host, p.updated_at));
    }
    out.push_str(&fold("END:VCALENDAR"));
    out
}
