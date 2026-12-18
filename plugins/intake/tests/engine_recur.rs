//! BK-05: recurring series (S6) and group bookings (S7).

use jiff::civil::{date, Date};
use lilith_plugin_intake::engine::group::{place, shrink, Placed};
use lilith_plugin_intake::engine::preset::resolve;
use lilith_plugin_intake::engine::recur::{expand, Freq, Series};
use lilith_plugin_intake::engine::zone::{local, zone};

fn series(first: &str, freq: Freq, count: Option<u32>, until: Option<Date>) -> Series {
    Series {
        first: first.parse().unwrap(),
        freq,
        count,
        until,
    }
}

#[test]
fn eight_weeks_with_one_blackout_keeps_seven_and_reports_one() {
    let tz = zone("America/Denver").unwrap();
    let s = series("2026-09-07T18:00", Freq::Weekly, Some(8), None);
    let off = date(2026, 10, 5);
    let e = expand(&s, &tz, 60, 12, &|d| d == off, &[]).unwrap();
    assert_eq!(e.kept.len(), 7);
    assert_eq!(e.skipped, vec![("2026-10-05".to_string(), "blocked")]);
    assert_eq!(e.kept.last().unwrap().n, 8);
}

#[test]
fn wall_time_holds_across_the_dst_switch() {
    let tz = zone("America/Denver").unwrap();
    let s = series("2026-10-26T18:00", Freq::Weekly, Some(3), None);
    let e = expand(&s, &tz, 60, 12, &|_| false, &[]).unwrap();
    for o in &e.kept {
        assert_eq!(local(o.start_ms, &tz).unwrap().time().hour(), 18);
    }
    assert_ne!(e.kept[1].start_ms - e.kept[0].start_ms, 7 * 86_400_000);
}

#[test]
fn monthly_from_the_31st_skips_short_months_and_until_stops() {
    let tz = zone("UTC").unwrap();
    let s = series("2026-01-31T10:00", Freq::Monthly, Some(4), None);
    let e = expand(&s, &tz, 30, 12, &|_| false, &[]).unwrap();
    assert_eq!(e.kept.len(), 2, "Jan 31 and Mar 31");
    assert_eq!(e.skipped.len(), 2);
    let u = series(
        "2026-01-05T10:00",
        Freq::Biweekly,
        None,
        Some(date(2026, 2, 10)),
    );
    assert_eq!(
        expand(&u, &tz, 30, 12, &|_| false, &[]).unwrap().kept.len(),
        3
    );
}

#[test]
fn a_series_needs_a_bound_within_the_maximum() {
    let tz = zone("UTC").unwrap();
    assert!(expand(
        &series("2026-01-05T10:00", Freq::Weekly, None, None),
        &tz,
        30,
        12,
        &|_| false,
        &[]
    )
    .is_err());
    assert!(expand(
        &series("2026-01-05T10:00", Freq::Weekly, Some(13), None),
        &tz,
        30,
        12,
        &|_| false,
        &[]
    )
    .is_err());
}

#[test]
fn a_party_of_six_drops_to_four_and_capacity_counts_people() {
    let r = resolve("preset = \"group-party\"\n[rules]\ncapacity = 10\nmin_party = 2")
        .unwrap()
        .rules;
    assert_eq!(place(&r, 0, 6).unwrap(), Placed::Confirmed);
    assert_eq!(shrink(&r, 6, 2).unwrap(), 4);
    assert!(
        shrink(&r, 6, 5).is_err(),
        "under the minimum: cancel instead"
    );
    assert!(shrink(&r, 6, 6).is_err());
    assert!(place(&r, 6, 6).is_err(), "no waitlist: refused");
    assert!(place(&r, 0, 1).is_err(), "under min_party");
    let w = resolve("preset = \"group-party\"\n[rules]\ncapacity = 10\nwaitlist = true")
        .unwrap()
        .rules;
    assert_eq!(place(&w, 6, 6).unwrap(), Placed::Waitlisted);
}
