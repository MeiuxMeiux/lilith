//! Bad ICS never panics: truncated, binary, absurd dates, huge durations, deep junk,
//! and a byte-level mutation sweep over a valid calendar.

use crate::common;

use common::{DAY, NOW};
use jiff::tz::TimeZone;
use lilith_plugin_calendar::{parse, Span};

fn run(b: &[u8]) -> usize {
    let w = Span::new(i64::MIN / 2, i64::MAX / 2).unwrap();
    parse::busy(b, &TimeZone::UTC, w).len()
}

#[test]
fn hostile_inputs_never_panic() {
    let cases: Vec<Vec<u8>> = vec![
        Vec::new(),
        b"BEGIN:VEVENT".to_vec(),
        b"END:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART:\r\nEND:VEVENT".to_vec(),
        b"BEGIN:VEVENT\nDTSTART:99999999T999999Z\nDTEND:00000000T000000Z\nEND:VEVENT".to_vec(),
        b"BEGIN:VEVENT\nDTSTART:20261122T100000Z\nDURATION:P99999999999999999999W\nEND:VEVENT"
            .to_vec(),
        b"BEGIN:VEVENT\nDTSTART:20261122T100000Z\nDURATION:-PT1H\nEND:VEVENT".to_vec(),
        b"BEGIN:VEVENT\nDTSTART;TZID=Nowhere/Land:2026\xff\xfe1122T1000\nEND:VEVENT".to_vec(),
        b"BEGIN:VEVENT\nDTSTART:2026\xc3\xa91122T100000Z\nDTEND:20261122T110000Z\nEND:VEVENT"
            .to_vec(),
        b"BEGIN:VEVENT\nDTSTART:20261122T100000Z\nDTEND:20261122T090000Z\nEND:VEVENT".to_vec(),
        (0u8..=255).cycle().take(70_000).collect(),
        " \r\n\t\r\n:::;;;===".repeat(5000).into_bytes(),
    ];
    for c in &cases {
        let _ = run(c);
    }
}

#[test]
fn mutation_sweep_never_panics() {
    let base = b"BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART;TZID=Europe/Paris:20261122T100000\r\n\
DTEND;VALUE=DATE:20261123\r\nDURATION:P1DT2H3M4S\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
    let marks = [0u8, b'\n', b' ', b':', b';', b'=', b'Z', b'T', 0xff, b'9'];
    for i in 0..base.len() {
        for m in marks {
            let mut b = base.to_vec();
            b[i] = m;
            let _ = run(&b);
            let _ = run(&b[..i]);
        }
    }
}

#[test]
fn spans_are_capped_and_windowed() {
    let one =
        "BEGIN:VEVENT\r\nDTSTART:20261122T100000Z\r\nDTEND:20261122T110000Z\r\nEND:VEVENT\r\n";
    let many = one.repeat(parse::MAX_SPANS + 10);
    assert_eq!(run(many.as_bytes()), parse::MAX_SPANS);
    let w = Span::new(NOW + 10 * DAY, NOW + 20 * DAY).unwrap();
    assert!(parse::busy(one.as_bytes(), &TimeZone::UTC, w).is_empty());
}
