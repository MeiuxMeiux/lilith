//! ics-in: stores start/end only, never panics on bad ICS, syncs every 10 minutes, and
//! a failure is banner state that keeps the last good copy.

use crate::common;

use common::{rig, Canned, TestSeal, DAY, HOUR, NOW, URL};
use jiff::tz::TimeZone;
use lilith_plugin_calendar::{parse, CalendarProvider, FetchFail, Health, IcsIn, Span, Synced};

const ICS: &str = "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:a\r\n\
SUMMARY:Secret dentist visit\r\nATTENDEE:mailto:ada@nocturne.example\r\n\
DTSTART:20261122T150000Z\r\nDTEND:20261122T160000Z\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART;TZID=America/New_York:20261123T090000\r\nDURATION:PT2H\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261125\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261124T100000Z\r\nDTEND:20261124T110000Z\r\nTRANSP:TRANSPARENT\r\nEND:VEVENT\r\n\
BEGIN:VEVENT\r\nDTSTART:20261124T120000Z\r\nDTEND:20261124T130000Z\r\nSTATUS:CANCELLED\r\nEND:VEVENT\r\n\
END:VCALENDAR\r\n";

fn ny() -> TimeZone {
    TimeZone::get("America/New_York").unwrap()
}
fn all() -> Span {
    Span::new(NOW - DAY, NOW + 30 * DAY).unwrap()
}

#[test]
fn parses_utc_tzid_duration_and_all_day() {
    let s = parse::busy(ICS.as_bytes(), &ny(), all());
    let nov22_15 = NOW + DAY + 5 * HOUR;
    assert_eq!(s[0], Span::new(nov22_15, nov22_15 + HOUR).unwrap());
    let nov23_14z = NOW + 2 * DAY + 4 * HOUR; // 09:00 New York = 14:00Z
    assert_eq!(s[1], Span::new(nov23_14z, nov23_14z + 2 * HOUR).unwrap());
    let nov25_ny = NOW + 4 * DAY - 5 * HOUR; // midnight New York = 05:00Z
    assert_eq!(s[2], Span::new(nov25_ny, nov25_ny + DAY).unwrap());
    assert_eq!(s.len(), 3, "transparent and cancelled are not busy");
}

#[test]
fn sync_stores_start_and_end_only_and_seals_the_address() {
    let r = rig();
    r.cal.set_import(URL, &TestSeal).unwrap();
    let f = Canned::new(vec![Ok(ICS.as_bytes().to_vec())]);
    assert_eq!(r.cal.sync(&f, &TestSeal, &ny()).unwrap(), Synced::Stored(3));
    assert_eq!(f.asked.lock().unwrap().as_slice(), [URL.to_string()]);
    let dump: Vec<(String,)> = r
        .store
        .read(|t| {
            t.all(
                "SELECT group_concat(quote(url_sealed)) FROM calendar_sources",
                [],
            )
        })
        .unwrap();
    assert!(
        !dump[0].0.to_lowercase().contains(&hex(URL)),
        "address never stored plain"
    );
    let cols: Vec<(String,)> = r
        .store
        .read(|t| t.all("SELECT name FROM pragma_table_info('calendar_busy')", []))
        .unwrap();
    let names: Vec<&str> = cols.iter().map(|c| c.0.as_str()).collect();
    assert_eq!(names, ["source", "gen", "start_ms", "end_ms"]);
    assert_eq!(IcsIn(r.cal.clone()).busy(all()).unwrap().len(), 3);
}

fn hex(s: &str) -> String {
    s.bytes().map(|b| format!("{b:02x}")).collect()
}

#[test]
fn sync_runs_every_ten_minutes_and_failure_is_a_banner() {
    let r = rig();
    let p = IcsIn(r.cal.clone());
    assert_eq!(p.health(), Health::Off);
    assert_eq!(
        r.cal.sync(&Canned::default(), &TestSeal, &ny()).unwrap(),
        Synced::Off
    );
    r.cal.set_import(URL, &TestSeal).unwrap();
    let f = Canned::new(vec![Ok(ICS.as_bytes().to_vec()), Err(FetchFail::Timeout)]);
    assert_eq!(r.cal.sync(&f, &TestSeal, &ny()).unwrap(), Synced::Stored(3));
    r.advance(9 * 60_000);
    assert_eq!(r.cal.sync(&f, &TestSeal, &ny()).unwrap(), Synced::NotDue);
    r.advance(60_000);
    assert!(matches!(
        r.cal.sync(&f, &TestSeal, &ny()).unwrap(),
        Synced::Failed(_)
    ));
    assert_eq!(
        p.busy(all()).unwrap().len(),
        3,
        "last good copy kept; never blocks"
    );
    assert!(matches!(p.health(), Health::Ok { .. }));
    r.advance(30 * 60_000);
    match p.health() {
        Health::Stale { error, .. } => assert_eq!(error, "timeout"),
        h => panic!("expected stale, got {h:?}"),
    }
    assert!(p
        .upsert(&lilith_plugin_calendar::Entry {
            uid: "x".into(),
            span: all(),
            summary: String::new(),
            place: String::new(),
            contact: String::new(),
        })
        .is_err());
    r.cal.clear_import().unwrap();
    assert!(p.busy(all()).unwrap().is_empty());
}

#[test]
fn never_synced_is_failing_not_blocking() {
    let r = rig();
    r.cal.set_import(URL, &TestSeal).unwrap();
    let f = Canned::new(vec![Err(FetchFail::Status(404))]);
    assert!(matches!(
        r.cal.sync(&f, &TestSeal, &ny()).unwrap(),
        Synced::Failed(_)
    ));
    let h = IcsIn(r.cal.clone()).health();
    assert_eq!(
        h,
        Health::Failing {
            error: "answered 404".into()
        }
    );
    assert!(IcsIn(r.cal.clone()).busy(all()).unwrap().is_empty());
}
