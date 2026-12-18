//! DS-12 request guards: off by default, lead time, horizon, closed weekday, blackout
//! range, length, three open per address, hourly limit per address, spam kept without
//! limits, and the public day grid saying why a day is not open.

mod request_rig;

use jiff::civil::date;
use lilith_anansi::Verdict;
use lilith_plugin_intake::request::{NewRequest, ReqAction as A};
use lilith_plugin_intake::IntakeError as E;
use request_rig::{act, ask, ask_at, details, local, on, rig, HOUR};

#[test]
fn off_unless_switched_on() {
    let r = rig();
    assert!(matches!(
        ask(&r, "a@nocturne.example", (2026, 12, 4)),
        Err(E::RequestsOff)
    ));
}

#[test]
fn lead_horizon_weekday_blackout_and_length() {
    let r = on();
    // NOW is Sat 2026-11-21 05:00 New York; 48 h lead -> Mon 23rd 05:00 earliest.
    assert!(matches!(
        ask(&r, "a@nocturne.example", (2026, 11, 22)),
        Err(E::TooSoon { .. })
    ));
    assert!(matches!(
        ask(&r, "a@nocturne.example", (2027, 11, 22)),
        Err(E::TooFar { .. })
    ));
    assert!(
        ask(&r, "a@nocturne.example", (2027, 11, 20)).is_ok(),
        "inside 12 months"
    );
    // Mondays off; the blackout range covers the 24th to the 26th inclusive.
    assert!(matches!(
        ask(&r, "b@nocturne.example", (2026, 11, 30)),
        Err(E::OutsideHours)
    ));
    for d in [24, 25, 26] {
        let e = ask(&r, "b@nocturne.example", (2026, 12, d));
        assert!(matches!(e, Err(E::Blocked { .. })), "{d}: {e:?}");
    }
    let (s, l) = (local(2026, 12, 4, 10, 0), 13 * HOUR);
    assert!(matches!(
        ask_at(&r, "b@nocturne.example", s, s + l),
        Err(E::Invalid(_))
    ));
    assert!(matches!(
        ask_at(&r, "b@nocturne.example", s, s),
        Err(E::Invalid(_))
    ));
    assert!(matches!(
        ask_at(&r, "not-an-email", s, s + HOUR),
        Err(E::Invalid(_))
    ));
}

#[test]
fn three_open_per_email_and_an_hourly_limit() {
    let r = on();
    let mail = "Ada@Nocturne.example";
    let ids: Vec<_> = [1, 2, 3]
        .map(|d| ask(&r, mail, (2026, 12, d)).unwrap())
        .to_vec();
    let fourth = ask(&r, "ada@nocturne.example", (2026, 12, 4));
    assert!(
        matches!(fourth, Err(E::TooManyOpen { max: 3 })),
        "{fourth:?}"
    );
    // Closing one frees a slot, but the hourly limit (3) still holds this hour.
    act(&r, &ids[0], A::Decline, false).unwrap();
    assert!(matches!(ask(&r, mail, (2026, 12, 4)), Err(E::EmailLimited)));
    r.advance(HOUR);
    assert!(ask(&r, mail, (2026, 12, 4)).is_ok());
}

#[test]
fn spam_is_kept_and_learns_nothing() {
    let r = on();
    for _ in 0..5 {
        let n = NewRequest {
            email: "bot@nocturne.example",
            name: "Bot",
            start_ms: local(2026, 12, 4, 20, 0),
            end_ms: local(2026, 12, 4, 23, 0),
            details: details(),
            source: "",
        };
        r.intake.submit_request(&n, Verdict::Spam).unwrap();
    }
    assert!(r.intake.list_requests(None, 50).unwrap().is_empty());
    assert_eq!(r.intake.list_requests(Some("spam"), 50).unwrap().len(), 5);
    assert!(
        ask(&r, "a@nocturne.example", (2026, 12, 4)).is_ok(),
        "spam holds no date"
    );
}

#[test]
fn availability_says_why() {
    let r = on();
    let id = ask(&r, "a@nocturne.example", (2026, 12, 4)).unwrap();
    act(&r, &id, A::Accept, false).unwrap();
    let grid = r.intake.availability(date(2026, 11, 22), 6).unwrap();
    let at = |d: &str| grid.iter().find(|g| g.0 == d).unwrap().1;
    assert_eq!(at("2026-11-22"), "too_soon");
    assert_eq!(at("2026-11-23"), "closed");
    assert_eq!(at("2026-11-24"), "open");
    let dec = r.intake.availability(date(2026, 12, 4), 22).unwrap();
    let at = |d: &str| dec.iter().find(|g| g.0 == d).unwrap().1;
    assert_eq!(at("2026-12-04"), "busy");
    assert_eq!(at("2026-12-25"), "blocked");
    let far = r.intake.availability(date(2027, 11, 25), 1).unwrap();
    assert_eq!(far[0].1, "too_far");
}
