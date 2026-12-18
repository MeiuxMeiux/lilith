//! BK-04: appointment slots with buffers across DST (S4) and multi-day rentals (S5).

use jiff::civil::{date, time};
use lilith_plugin_intake::engine::preset::resolve;
use lilith_plugin_intake::engine::slots::{day_slots, overlaps, Hours};
use lilith_plugin_intake::engine::span::{rental, stay};
use lilith_plugin_intake::engine::zone::{parse_local, zone};

fn hours(o: i8, c: i8) -> Hours {
    Hours {
        open: time(o, 0, 0, 0),
        close: time(c, 0, 0, 0),
    }
}

#[test]
fn buffers_space_slots_and_busy_spans_knock_out_neighbours() {
    let tz = zone("America/Chicago").unwrap();
    let d = date(2026, 6, 10);
    assert_eq!(
        day_slots(d, &tz, hours(9, 12), 30, 10, &[]).unwrap().len(),
        4
    );
    let busy = (
        parse_local("2026-06-10T10:30", &tz).unwrap(),
        parse_local("2026-06-10T11:00", &tz).unwrap(),
    );
    let s = day_slots(d, &tz, hours(9, 12), 30, 10, &[busy]).unwrap();
    assert_eq!(s.len(), 2);
    assert!(s.iter().all(|&x| !overlaps(x, busy)));
}

#[test]
fn spring_forward_skips_the_missing_hour() {
    let tz = zone("America/New_York").unwrap();
    let s = day_slots(date(2026, 3, 8), &tz, hours(1, 5), 30, 0, &[]).unwrap();
    assert_eq!(s.len(), 6, "02:00 and 02:30 do not exist");
}

#[test]
fn fall_back_never_offers_the_same_hour_twice() {
    let tz = zone("America/New_York").unwrap();
    let s = day_slots(date(2026, 11, 1), &tz, hours(1, 5), 30, 0, &[]).unwrap();
    assert_eq!(s.len(), 8);
    assert!(s.windows(2).all(|w| w[0].0 < w[1].0 && w[0].1 <= w[1].0));
}

#[test]
fn bad_slot_settings_are_refused() {
    let tz = zone("UTC").unwrap();
    assert!(day_slots(date(2026, 1, 1), &tz, hours(9, 9), 30, 0, &[]).is_err());
    assert!(day_slots(date(2026, 1, 1), &tz, hours(9, 17), 0, 0, &[]).is_err());
}

#[test]
fn three_nights_priced_with_optional_deposit_and_back_to_back_turnover() {
    let r = resolve("preset = \"rental-days\"").unwrap().rules;
    let tz = zone("Europe/Berlin").unwrap();
    let (s, q) = rental(&r, &tz, date(2026, 7, 1), date(2026, 7, 4)).unwrap();
    assert_eq!(
        (s.nights, q.total_cents, q.deposit_cents),
        (3, 60_000, 15_000)
    );
    let next = stay(&r, &tz, date(2026, 7, 4), date(2026, 7, 6)).unwrap();
    assert!(!overlaps(
        (s.start_ms, s.end_ms),
        (next.start_ms, next.end_ms)
    ));
    let clash = stay(&r, &tz, date(2026, 7, 3), date(2026, 7, 5)).unwrap();
    assert!(overlaps(
        (s.start_ms, s.end_ms),
        (clash.start_ms, clash.end_ms)
    ));
    assert!(stay(&r, &tz, date(2026, 7, 4), date(2026, 7, 4)).is_err());
}

#[test]
fn a_stay_across_the_autumn_switch_still_counts_calendar_nights() {
    let r = resolve("preset = \"rental-days\"").unwrap().rules;
    let tz = zone("Europe/Berlin").unwrap();
    let s = stay(&r, &tz, date(2026, 10, 24), date(2026, 10, 26)).unwrap();
    assert_eq!(s.nights, 2);
    assert_eq!(
        s.end_ms - s.start_ms,
        (2 * 24 - 4 + 1) * 3_600_000,
        "one extra hour"
    );
}
