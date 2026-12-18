//! DS-12 holds: a hold keeps the date for its days, the expiry job frees it on time
//! (logged as the system), and request mode never needs a price.

mod request_rig;

use lilith_plugin_intake::request::{ReqAction as A, ReqStatus as S};
use lilith_plugin_intake::IntakeError;
use request_rig::{act, ask, on, status, DAY};

const D1: (i16, i8, i8) = (2026, 12, 4);

#[test]
fn hold_expires_on_time_and_frees_the_date() {
    let r = on();
    let a = ask(&r, "a@nocturne.example", D1).unwrap();
    act(&r, &a, A::Hold, false).unwrap();
    assert!(matches!(
        ask(&r, "b@nocturne.example", D1),
        Err(IntakeError::DayFull { .. })
    ));
    r.advance(5 * DAY - 1);
    assert_eq!(r.intake.expire_holds().unwrap(), 0);
    assert_eq!(status(&r, &a), "held");
    r.advance(1);
    assert_eq!(r.intake.expire_holds().unwrap(), 1);
    assert_eq!(status(&r, &a), "expired");
    assert!(
        ask(&r, "b@nocturne.example", D1).is_ok(),
        "the date is free again"
    );
    let log = r.intake.request_log(&a).unwrap();
    assert_eq!(
        log.last().map(|e| (e.action.as_str(), e.actor.as_str())),
        Some(("expire", "system"))
    );
    assert!(matches!(
        act(&r, &a, A::Accept, false),
        Err(IntakeError::Illegal { .. })
    ));
}

#[test]
fn no_price_is_needed_and_quotes_still_work() {
    let r = on();
    let id = ask(&r, "a@nocturne.example", D1).unwrap();
    assert_eq!(act(&r, &id, A::Accept, false).unwrap(), S::Accepted);
    let q = "SELECT COUNT(*) FROM intake_quotes";
    let (n,) = r.store.read(|t| t.one::<(i64,)>(q, [])).unwrap();
    assert_eq!(n, 0, "accept wrote no quote");
    assert!(
        r.quoted(DAY) != lilith_store::Ulid::default(),
        "quotes still work"
    );
}
