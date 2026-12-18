//! BK-01: UTC storage, venue + viewer display, DST gap and fold, touring case (S10).

use jiff::civil::date;
use lilith_plugin_intake::engine::zone::{day_hours, local, parse_local, show, zone};
use lilith_plugin_intake::engine::EngineError;

#[test]
fn unknown_zone_is_refused() {
    assert!(matches!(zone("Mars/Olympus"), Err(EngineError::Zone(_))));
}

#[test]
fn spring_forward_gap_is_refused_not_moved() {
    let ny = zone("America/New_York").unwrap();
    let e = parse_local("2026-03-08T02:30", &ny).unwrap_err();
    assert!(matches!(e, EngineError::Gap { .. }), "{e}");
    assert!(parse_local("2026-03-08T03:30", &ny).is_ok());
}

#[test]
fn fall_back_fold_takes_the_first_occurrence() {
    let ny = zone("America/New_York").unwrap();
    let ms = parse_local("2026-11-01T01:30", &ny).unwrap();
    // First 1:30 is EDT (UTC-4) = 05:30Z.
    let utc = zone("UTC").unwrap();
    assert_eq!(local(ms, &utc).unwrap().to_string(), "2026-11-01T05:30:00");
}

#[test]
fn switch_days_are_23_and_25_hours() {
    let la = zone("America/Los_Angeles").unwrap();
    assert_eq!(day_hours(date(2026, 3, 8), &la).unwrap(), 23);
    assert_eq!(day_hours(date(2026, 11, 1), &la).unwrap(), 25);
    assert_eq!(day_hours(date(2026, 7, 4), &la).unwrap(), 24);
}

#[test]
fn touring_artist_sees_venue_time_and_own_time() {
    let la = zone("America/Los_Angeles").unwrap();
    let ny = zone("America/New_York").unwrap();
    let ms = parse_local("2026-12-19T20:00", &la).unwrap();
    let s = show(ms, &la, &ny).unwrap();
    assert_eq!(s.venue, "Sat 19 Dec 2026, 8:00 PM PST");
    assert_eq!(s.viewer.as_deref(), Some("Sat 19 Dec 2026, 11:00 PM EST"));
}

#[test]
fn same_clock_shows_one_time() {
    let la = zone("America/Los_Angeles").unwrap();
    let ms = parse_local("2026-12-19T20:00", &la).unwrap();
    assert_eq!(show(ms, &la, &la).unwrap().viewer, None);
}

#[test]
fn stored_utc_round_trips_through_the_venue_zone() {
    let tz = zone("Europe/Berlin").unwrap();
    let ms = parse_local("2026-06-01T18:15", &tz).unwrap();
    assert_eq!(local(ms, &tz).unwrap().to_string(), "2026-06-01T18:15:00");
}
