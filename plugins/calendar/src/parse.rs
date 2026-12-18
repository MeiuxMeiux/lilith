//! ICS import (ics-in): busy spans only. Unfolds lines, reads DTSTART / DTEND /
//! DURATION of each VEVENT and drops everything else (titles, attendees, notes).
//! Cancelled and TRANSP:TRANSPARENT events are not busy. Never panics: a line it
//! cannot read is skipped. Recurrence (RRULE) is not expanded: the first instance counts.

use jiff::tz::TimeZone;

use crate::parse_time::{duration, when, DAY_MS};
use crate::provider::Span;

/// Largest body read (also the egress size cap for the import capability).
pub const MAX_ICS_BYTES: usize = 2 * 1024 * 1024;
/// Most busy spans kept from one import.
pub const MAX_SPANS: usize = 5_000;

#[derive(Default)]
struct Ev {
    start: Option<(i64, bool)>,
    end: Option<i64>,
    dur: Option<i64>,
    free: bool,
}

/// Busy spans in `bytes` that overlap `window`, sorted. Floating times and unknown
/// TZIDs read in `tz` (the owner's zone).
pub fn busy(bytes: &[u8], tz: &TimeZone, window: Span) -> Vec<Span> {
    let cut = bytes.len().min(MAX_ICS_BYTES);
    let text = String::from_utf8_lossy(&bytes[..cut]);
    let mut out = Vec::new();
    let mut ev: Option<Ev> = None;
    for line in unfold(&text) {
        let (head, value) = match line.split_once(':') {
            Some(p) => p,
            None => continue,
        };
        let mut parts = head.split(';');
        let name = parts.next().unwrap_or("").to_ascii_uppercase();
        let params: Vec<&str> = parts.collect();
        match (name.as_str(), ev.as_mut()) {
            ("BEGIN", None) if value.eq_ignore_ascii_case("VEVENT") => ev = Some(Ev::default()),
            ("END", Some(_)) if value.eq_ignore_ascii_case("VEVENT") => {
                if let Some(s) = ev.take().and_then(finish) {
                    if s.overlaps(&window) && out.len() < MAX_SPANS {
                        out.push(s);
                    }
                }
            }
            ("DTSTART", Some(e)) => e.start = when(value, &params, tz),
            ("DTEND", Some(e)) => e.end = when(value, &params, tz).map(|w| w.0),
            ("DURATION", Some(e)) => e.dur = duration(value),
            ("STATUS", Some(e)) if value.trim().eq_ignore_ascii_case("CANCELLED") => e.free = true,
            ("TRANSP", Some(e)) if value.trim().eq_ignore_ascii_case("TRANSPARENT") => {
                e.free = true
            }
            _ => {}
        }
    }
    out.sort();
    out
}

fn finish(e: Ev) -> Option<Span> {
    let (start, all_day) = e.start?;
    if e.free {
        return None;
    }
    let end = match (e.end, e.dur) {
        (Some(end), _) => end,
        (None, Some(d)) => start.checked_add(d)?,
        (None, None) if all_day => start.checked_add(DAY_MS)?,
        _ => return None,
    };
    Span::new(start, end).ok()
}

/// Logical lines: CRLF or LF, a leading space or tab continues the previous line.
fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.split('\n') {
        let raw = raw.strip_suffix('\r').unwrap_or(raw);
        match (raw.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ => lines.push(raw.to_string()),
        }
    }
    lines
}
