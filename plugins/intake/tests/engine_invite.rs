//! BK-07: .ics invites. S10 (owner NY, venue LA): TZID is the venue zone with its
//! VTIMEZONE, wall time 20:00 venue. S11: a reschedule keeps the UID, SEQUENCE + 1;
//! a cancel says METHOD:CANCEL. Lines are CRLF, folded at 75 octets, text escaped.

use lilith_plugin_intake::engine::invite::{esc, fold, ics, Invite, Method};
use lilith_plugin_intake::engine::zone::{parse_local, zone};

fn base<'a>(start: i64, tz: &'a str) -> Invite<'a> {
    Invite {
        method: Method::Request,
        uid: "01NOCTURNE",
        host: "nocturne.example",
        sequence: 0,
        stamp_ms: start - 86_400_000,
        start_ms: start,
        end_ms: start + 3 * 3_600_000,
        tz,
        summary: "Nocturne, live",
        location: "Nocturne Hall; Los Angeles",
        organizer: "owner@nocturne.example",
        attendee: "ada@nocturne.example",
    }
}

fn has(s: &str, line: &str) -> bool {
    s.split("\r\n").any(|l| l == line)
}

#[test]
fn s10_venue_tzid_and_vtimezone() {
    let la = zone("America/Los_Angeles").unwrap();
    let start = parse_local("2026-12-04T20:00", &la).unwrap();
    let s = ics(&base(start, "America/Los_Angeles")).unwrap();
    assert!(has(&s, "METHOD:REQUEST"));
    assert!(has(&s, "DTSTART;TZID=America/Los_Angeles:20261204T200000"));
    assert!(has(&s, "DTEND;TZID=America/Los_Angeles:20261204T230000"));
    assert!(has(&s, "TZID:America/Los_Angeles"));
    // The last change before December is the November fall back to PST.
    assert!(has(&s, "BEGIN:STANDARD") && has(&s, "TZOFFSETTO:-0800"));
    assert!(has(&s, "TZOFFSETFROM:-0700") && has(&s, "DTSTART:20261101T020000"));
    assert!(has(&s, "SUMMARY:Nocturne\\, live"));
    assert!(has(&s, "LOCATION:Nocturne Hall\\; Los Angeles"));
    assert!(has(&s, "SEQUENCE:0") && has(&s, "STATUS:CONFIRMED"));
    assert!(s.ends_with("END:VCALENDAR\r\n"));
    assert!(s.split("\r\n").all(|l| l.len() <= 75));
}

#[test]
fn s11_reschedule_keeps_uid_and_bumps_sequence_cancel_says_so() {
    let la = zone("America/Los_Angeles").unwrap();
    let start = parse_local("2026-12-04T20:00", &la).unwrap();
    let first = ics(&base(start, "America/Los_Angeles")).unwrap();
    let moved = Invite {
        sequence: 1,
        start_ms: start + 86_400_000,
        end_ms: start + 86_400_000 + 3 * 3_600_000,
        ..base(start, "America/Los_Angeles")
    };
    let second = ics(&moved).unwrap();
    let uid = "UID:01NOCTURNE@nocturne.example";
    assert!(has(&first, uid) && has(&second, uid));
    assert!(has(&second, "SEQUENCE:1"));
    assert!(has(
        &second,
        "DTSTART;TZID=America/Los_Angeles:20261205T200000"
    ));
    let gone = ics(&Invite {
        method: Method::Cancel,
        sequence: 2,
        ..moved
    })
    .unwrap();
    assert!(has(&gone, "METHOD:CANCEL") && has(&gone, "STATUS:CANCELLED"));
    assert!(has(&gone, "SEQUENCE:2") && has(&gone, uid));
}

#[test]
fn a_span_across_spring_forward_lists_both_offsets() {
    let ny = zone("America/New_York").unwrap();
    let start = parse_local("2026-03-07T15:00", &ny).unwrap();
    let mut i = base(start, "America/New_York");
    i.end_ms = parse_local("2026-03-09T11:00", &ny).unwrap();
    let s = ics(&i).unwrap();
    assert!(has(&s, "BEGIN:DAYLIGHT") && has(&s, "DTSTART:20260308T020000"));
    assert!(has(&s, "DTEND;TZID=America/New_York:20260309T110000"));
}

#[test]
fn utc_uses_z_and_no_vtimezone() {
    let s = ics(&base(1_796_000_000_000, "UTC")).unwrap();
    assert!(!s.contains("VTIMEZONE"));
    assert!(s
        .split("\r\n")
        .any(|l| l.starts_with("DTSTART:") && l.ends_with('Z')));
    assert!(ics(&base(0, "Mars/Olympus")).is_err());
}

#[test]
fn escape_and_fold() {
    assert_eq!(esc("a\\b;c,d\ne\u{7}"), "a\\\\b\\;c\\,d\\ne");
    let long = "X".repeat(160);
    let f = fold(&long);
    assert!(f.split("\r\n").all(|l| l.len() <= 75));
    assert_eq!(f.replace("\r\n ", "").trim_end(), long);
    let wide = fold(&"é".repeat(60));
    assert!(wide.split("\r\n").all(|l| l.len() <= 75));
}
