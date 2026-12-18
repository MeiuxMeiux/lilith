//! iCalendar output (RFC 5545): CRLF lines folded at 75 octets without splitting a
//! UTF-8 character, TEXT escaped, times in UTC. Used by the ics-out feed.

use jiff::Timestamp;

use crate::provider::Span;

/// Feed metadata.
#[derive(Debug, Clone)]
pub struct FeedMeta<'a> {
    /// Product name for PRODID and the calendar name.
    pub product: &'a str,
    /// Domain for UIDs (`<uid>@<domain>`).
    pub domain: &'a str,
    pub now_ms: i64,
}

/// One event as the feed writes it.
#[derive(Debug, Clone)]
pub struct FeedEvent {
    pub uid: String,
    pub span: Span,
    pub summary: String,
    pub place: String,
    pub contact: String,
    pub cancelled: bool,
    pub seq: i64,
}

/// `YYYYMMDDTHHMMSSZ` for a Unix millisecond (out of range clamps to the epoch).
pub fn utc(ms: i64) -> String {
    let ts = Timestamp::from_millisecond(ms).unwrap_or(Timestamp::UNIX_EPOCH);
    ts.strftime("%Y%m%dT%H%M%SZ").to_string()
}

/// Escape a TEXT value (RFC 5545 3.3.11); bare CRs are dropped.
pub fn text(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => o.push_str("\\\\"),
            ';' => o.push_str("\\;"),
            ',' => o.push_str("\\,"),
            '\n' => o.push_str("\\n"),
            c if c.is_control() => {}
            c => o.push(c),
        }
    }
    o
}

/// Append one content line, folded so no physical line exceeds 75 octets.
pub fn fold(out: &mut String, line: &str) {
    let mut rest = line;
    let mut first = true;
    loop {
        let max = if first { 75 } else { 74 };
        if rest.len() <= max {
            if !first {
                out.push(' ');
            }
            out.push_str(rest);
            out.push_str("\r\n");
            return;
        }
        let mut cut = max;
        while !rest.is_char_boundary(cut) {
            cut -= 1;
        }
        if !first {
            out.push(' ');
        }
        out.push_str(&rest[..cut]);
        out.push_str("\r\n");
        rest = &rest[cut..];
        first = false;
    }
}

fn vevent(out: &mut String, m: &FeedMeta<'_>, e: &FeedEvent) {
    fold(out, "BEGIN:VEVENT");
    fold(out, &format!("UID:{}@{}", text(&e.uid), text(m.domain)));
    fold(out, &format!("DTSTAMP:{}", utc(m.now_ms)));
    fold(out, &format!("DTSTART:{}", utc(e.span.start_ms)));
    fold(out, &format!("DTEND:{}", utc(e.span.end_ms)));
    fold(out, &format!("SUMMARY:{}", text(&e.summary)));
    if !e.place.is_empty() {
        fold(out, &format!("LOCATION:{}", text(&e.place)));
    }
    if !e.contact.is_empty() {
        fold(out, &format!("DESCRIPTION:{}", text(&e.contact)));
    }
    let status = if e.cancelled {
        "CANCELLED"
    } else {
        "CONFIRMED"
    };
    fold(out, &format!("STATUS:{status}"));
    fold(out, &format!("SEQUENCE:{}", e.seq.max(0)));
    fold(out, "END:VEVENT");
}

/// A whole `METHOD:PUBLISH` calendar holding `events`.
pub fn calendar(m: &FeedMeta<'_>, events: &[FeedEvent]) -> String {
    let mut out = String::new();
    fold(&mut out, "BEGIN:VCALENDAR");
    fold(&mut out, "VERSION:2.0");
    fold(
        &mut out,
        &format!("PRODID:-//{}//Calendar//EN", text(m.product)),
    );
    fold(&mut out, "CALSCALE:GREGORIAN");
    fold(&mut out, "METHOD:PUBLISH");
    fold(
        &mut out,
        &format!("X-WR-CALNAME:{}", text(&format!("{} bookings", m.product))),
    );
    fold(&mut out, "REFRESH-INTERVAL;VALUE=DURATION:PT15M");
    for e in events {
        vevent(&mut out, m, e);
    }
    fold(&mut out, "END:VCALENDAR");
    out
}
