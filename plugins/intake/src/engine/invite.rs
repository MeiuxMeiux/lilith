//! Calendar invites (BK-07): one VEVENT as METHOD:REQUEST or METHOD:CANCEL (RFC 5546).
//! Times are the venue wall clock with `TZID=<venue IANA zone>` and a VTIMEZONE built from
//! the zone's real transitions around the booking (UTC bookings use `Z`). The UID is the
//! first request of a correction chain, and SEQUENCE is the number of changes in it, so a
//! reschedule updates the attendee's entry instead of adding a second one.

use jiff::tz::{Offset, TimeZone};
use jiff::{Timestamp, ToSpan};

use super::zone::{local, zone};
use super::{EngineError, Result};

/// REQUEST (new or updated) or CANCEL.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    Request,
    Cancel,
}

/// What the invite says; `uid` is the chain root id, `sequence` its change count.
#[derive(Debug, Clone)]
pub struct Invite<'a> {
    pub method: Method,
    pub uid: &'a str,
    pub host: &'a str,
    pub sequence: u32,
    pub stamp_ms: i64,
    pub start_ms: i64,
    pub end_ms: i64,
    pub tz: &'a str,
    pub summary: &'a str,
    pub location: &'a str,
    pub organizer: &'a str,
    pub attendee: &'a str,
}

/// RFC 5545 TEXT escaping (backslash, semicolon, comma, newline; other controls dropped).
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

/// One content line folded at 75 octets on char boundaries, CRLF-ended.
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
    out + "\r\n"
}

fn ts(ms: i64) -> Result<Timestamp> {
    Timestamp::from_millisecond(ms).map_err(|_| EngineError::Invalid(format!("bad time {ms}")))
}

fn off(o: Offset) -> String {
    let s = o.seconds();
    let (sign, a) = (if s < 0 { '-' } else { '+' }, s.abs());
    format!("{sign}{:02}{:02}", a / 3600, a % 3600 / 60)
}

/// The zone's sub-components covering `[start, end]`: the last transition at or before
/// start, then every one before end. A zone with no transitions gets one fixed STANDARD.
fn vtimezone(tz: &TimeZone, name: &str, start: Timestamp, end: Timestamp) -> Vec<String> {
    let mut v = vec!["BEGIN:VTIMEZONE".to_string(), format!("TZID:{name}")];
    let next = start.checked_add(1.second()).unwrap_or(start);
    let mut ts: Vec<_> = tz.preceding(next).take(1).collect();
    ts.extend(tz.following(start).take_while(|t| t.timestamp() <= end));
    if ts.is_empty() {
        let o = off(tz.to_offset(start));
        v.extend(["BEGIN:STANDARD".into(), "DTSTART:19700101T000000".into()]);
        v.extend([format!("TZOFFSETFROM:{o}"), format!("TZOFFSETTO:{o}")]);
        v.push("END:STANDARD".into());
    }
    for t in ts {
        let kind = ["STANDARD", "DAYLIGHT"][usize::from(t.dst().is_dst())];
        let at = t.timestamp();
        let before = tz.to_offset(at.checked_sub(1.second()).unwrap_or(at));
        let wall = before.to_datetime(at).strftime("%Y%m%dT%H%M%S");
        v.push(format!("BEGIN:{kind}"));
        v.push(format!("DTSTART:{wall}"));
        v.push(format!("TZOFFSETFROM:{}", off(before)));
        v.push(format!("TZOFFSETTO:{}", off(t.offset())));
        v.push(format!("TZNAME:{}", esc(t.abbreviation())));
        v.push(format!("END:{kind}"));
    }
    v.push("END:VTIMEZONE".into());
    v
}

/// The whole calendar object (CRLF lines, folded).
pub fn ics(i: &Invite<'_>) -> Result<String> {
    let tz = zone(i.tz)?;
    let (s, e) = (ts(i.start_ms)?, ts(i.end_ms.max(i.start_ms))?);
    let name = tz.iana_name().unwrap_or("UTC").to_string();
    let utc = name == "UTC" || name == "Etc/UTC";
    let when = |ms: i64, t: Timestamp| -> Result<String> {
        Ok(if utc {
            format!(":{}", t.strftime("%Y%m%dT%H%M%SZ"))
        } else {
            format!(";TZID={name}:{}", local(ms, &tz)?.strftime("%Y%m%dT%H%M%S"))
        })
    };
    let (method, status) = match i.method {
        Method::Request => ("REQUEST", "CONFIRMED"),
        Method::Cancel => ("CANCEL", "CANCELLED"),
    };
    let mut v = vec!["BEGIN:VCALENDAR".to_string(), "VERSION:2.0".into()];
    v.push("PRODID:-//lilith//booking//EN".into());
    v.push(format!("METHOD:{method}"));
    if !utc {
        v.extend(vtimezone(&tz, &name, s, e));
    }
    v.push("BEGIN:VEVENT".into());
    v.push(format!("UID:{}@{}", esc(i.uid), esc(i.host)));
    v.push(format!("SEQUENCE:{}", i.sequence));
    v.push(format!(
        "DTSTAMP:{}",
        ts(i.stamp_ms)?.strftime("%Y%m%dT%H%M%SZ")
    ));
    v.push(format!("DTSTART{}", when(i.start_ms, s)?));
    v.push(format!("DTEND{}", when(i.end_ms.max(i.start_ms), e)?));
    v.push(format!("SUMMARY:{}", esc(i.summary)));
    if !i.location.is_empty() {
        v.push(format!("LOCATION:{}", esc(i.location)));
    }
    v.push(format!("STATUS:{status}"));
    v.push(format!("ORGANIZER:mailto:{}", esc(i.organizer)));
    v.push(format!(
        "ATTENDEE;ROLE=REQ-PARTICIPANT:mailto:{}",
        esc(i.attendee)
    ));
    v.extend(["END:VEVENT".into(), "END:VCALENDAR".into()]);
    Ok(v.iter().map(|l| fold(l)).collect())
}
