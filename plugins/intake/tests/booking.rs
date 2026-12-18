//! Booking: concurrent overlapping bookings (exactly one wins), every rule refusal typed
//! and writing nothing, expired quotes refused, settings applied live without restart.

mod common;

use std::sync::{Arc, Barrier};

use common::{local, rig, DAY, HOUR, SETTINGS, TZ};
use lilith_plugin_intake::{IntakeError, Status};

/// Monday 2026-11-23, 10:00 New York.
fn monday_10() -> i64 {
    local(2026, 11, 23, 10, 0)
}

#[test]
fn two_concurrent_overlapping_bookings_exactly_one_wins() {
    for round in 0..8 {
        let r = rig();
        let (a, b) = (r.quoted(7 * DAY), r.quoted(7 * DAY));
        let gate = Arc::new(Barrier::new(2));
        let start = monday_10() + i64::from(round) * 60_000;
        let run = |id, at| {
            let (i, g) = (r.intake.clone(), gate.clone());
            std::thread::spawn(move || {
                g.wait();
                i.book(id, at)
            })
        };
        // Half an hour apart with one-hour slots: they overlap.
        let (ta, tb) = (run(a, start), run(b, start + HOUR / 2));
        let res = [ta.join().unwrap(), tb.join().unwrap()];
        let wins = res.iter().filter(|x| x.is_ok()).count();
        assert_eq!(wins, 1, "round {round}: {res:?}");
        let lost = res.iter().find_map(|x| x.as_ref().err()).unwrap();
        assert!(matches!(lost, IntakeError::Taken), "{lost}");
        assert_eq!(r.intake.booked(0, i64::MAX).unwrap().len(), 1);
        let st = [a, b].map(|i| r.intake.inquiry(i).unwrap().status);
        assert_eq!(st.iter().filter(|s| **s == Status::Booked).count(), 1);
    }
}

#[test]
fn rules_refuse_typed_and_write_nothing() {
    let r = rig();
    let id = r.quoted(30 * DAY);
    let events = r.intake.events(id).unwrap().len();
    let thanksgiving = local(2026, 11, 26, 10, 0);
    let e = r.intake.book(id, thanksgiving).unwrap_err();
    assert!(
        matches!(&e, IntakeError::Blocked { date } if date == "2026-11-26"),
        "{e}"
    );
    for at in [
        local(2026, 11, 23, 8, 30),  // before opening
        local(2026, 11, 23, 16, 30), // ends after closing
        local(2026, 11, 28, 10, 0),  // Saturday: closed
    ] {
        let e = r.intake.book(id, at).unwrap_err();
        assert!(matches!(e, IntakeError::OutsideHours), "{e}");
    }
    // Monday 09:00 New York is 14:00Z; now is Saturday 10:00Z + 24h lead = Sunday.
    // Advance to Sunday 15:00Z: Monday 09:00 is then under 24h away.
    r.advance(DAY + 5 * HOUR);
    let e = r.intake.book(id, local(2026, 11, 23, 9, 0)).unwrap_err();
    assert!(matches!(e, IntakeError::TooSoon { .. }), "{e}");
    assert_eq!(r.intake.events(id).unwrap().len(), events);
    assert_eq!(r.intake.inquiry(id).unwrap().status, Status::Quoted);
    assert!(r.intake.booked(0, i64::MAX).unwrap().is_empty());
}

#[test]
fn max_per_day_refuses_the_third() {
    let r = rig();
    for h in [9, 11] {
        r.intake
            .book(r.quoted(DAY * 7), local(2026, 11, 23, h, 0))
            .unwrap();
    }
    let third = r.quoted(DAY * 7);
    let e = r
        .intake
        .book(third, local(2026, 11, 23, 14, 0))
        .unwrap_err();
    assert!(
        matches!(&e, IntakeError::DayFull { date, max: 2 } if date == "2026-11-23"),
        "{e}"
    );
    // The next local day is free; the booking records the owner tz and local date.
    let b = r.intake.book(third, local(2026, 11, 24, 14, 0)).unwrap();
    assert_eq!((b.day.as_str(), b.tz.as_str()), ("2026-11-24", TZ));
}

#[test]
fn expired_quote_cannot_book() {
    let r = rig();
    let id = r.quoted(2 * DAY);
    r.advance(2 * DAY);
    let e = r.intake.book(id, monday_10() + DAY).unwrap_err();
    assert!(matches!(e, IntakeError::QuoteExpired { .. }), "{e}");
    let fresh = r.inquiry();
    let e = r.intake.book(fresh, monday_10() + DAY).unwrap_err();
    assert!(
        matches!(
            e,
            IntakeError::Illegal {
                from: "new",
                action: "book"
            }
        ),
        "{e}"
    );
}

#[test]
fn settings_change_applies_without_restart() {
    let r = rig();
    let (a, b) = (r.quoted(7 * DAY), r.quoted(7 * DAY));
    let sat = local(2026, 11, 28, 10, 0);
    assert!(matches!(
        r.intake.book(a, sat),
        Err(IntakeError::OutsideHours)
    ));
    r.save(&SETTINGS.replace(
        r#""sat_open":"""#,
        r#""sat_open":"10:00","sat_close":"12:00""#,
    ));
    let booked = r.intake.book(a, sat).unwrap();
    assert_eq!(booked.end_ms - booked.start_ms, HOUR);
    // Slot length and blocked dates follow the next save too, on the same handle.
    r.save(
        &SETTINGS
            .replace(r#""slot_minutes":60"#, r#""slot_minutes":90"#)
            .replace("2026-11-26", "2026-11-24"),
    );
    assert!(matches!(
        r.intake.book(b, local(2026, 11, 24, 10, 0)),
        Err(IntakeError::Blocked { .. })
    ));
    let long = r.intake.book(b, local(2026, 11, 26, 10, 0)).unwrap();
    assert_eq!(long.end_ms - long.start_ms, 90 * 60_000);
}
