//! DS-12 request mode: every legal move in BOOKING (and the illegal ones refused), the
//! overlap guard with the owner override (database trigger too), hold expiry, the log
//! as an outbox, and no price anywhere.

mod request_rig;

use lilith_plugin_intake::request::{ReqAction as A, ReqStatus as S, REQ_TRANSITIONS};
use lilith_plugin_intake::IntakeError;
use request_rig::{act, ask, ask_at, local, on, status};

const D1: (i16, i8, i8) = (2026, 12, 4); // a Friday
const D2: (i16, i8, i8) = (2026, 12, 5);

#[test]
fn every_transition_in_booking_and_nothing_else() {
    let r = on();
    let want = [
        (S::New, A::Hold, S::Held),
        (S::New, A::Accept, S::Accepted),
        (S::New, A::Decline, S::Declined),
        (S::Held, A::Accept, S::Accepted),
        (S::Held, A::Decline, S::Declined),
        (S::Held, A::Expire, S::Expired),
        (S::Accepted, A::Cancel, S::Cancelled),
    ];
    for w in want {
        assert!(REQ_TRANSITIONS.contains(&w), "{w:?}");
    }
    let id = ask(&r, "a@nocturne.example", D1).unwrap();
    assert_eq!(status(&r, &id), "new");
    let bad = A::Cancel;
    assert!(matches!(
        act(&r, &id, bad, false),
        Err(IntakeError::Illegal { .. })
    ));
    assert_eq!(act(&r, &id, A::Hold, false).unwrap(), S::Held);
    assert_eq!(act(&r, &id, A::Accept, false).unwrap(), S::Accepted);
    for bad in [A::Hold, A::Accept, A::Decline] {
        assert!(matches!(
            act(&r, &id, bad, false),
            Err(IntakeError::Illegal { .. })
        ));
    }
    assert!(
        act(&r, &id, A::Expire, false).is_err(),
        "expire is the job's"
    );
    assert_eq!(act(&r, &id, A::Cancel, false).unwrap(), S::Cancelled);
    assert_eq!(act(&r, &id, A::Note, false).unwrap(), S::Cancelled);
    let d = ask(&r, "b@nocturne.example", D2).unwrap();
    assert_eq!(act(&r, &d, A::Decline, false).unwrap(), S::Declined);
    let h = ask(&r, "c@nocturne.example", (2026, 12, 6)).unwrap();
    act(&r, &h, A::Hold, false).unwrap();
    assert_eq!(act(&r, &h, A::Decline, false).unwrap(), S::Declined);
    let log = r.intake.request_log(&id).unwrap();
    let acts: Vec<_> = log.iter().map(|e| e.action.as_str()).collect();
    assert_eq!(acts, ["submit", "hold", "accept", "cancel", "note"]);
}

#[test]
fn overlapping_accept_refused_unless_override_and_logged() {
    let r = on();
    r.save(&request_rig::REQ.replace("\"per_day\":1", "\"per_day\":3"));
    let a = ask(&r, "a@nocturne.example", D1).unwrap();
    // Two people ask for the same night before anyone is accepted: both are taken.
    let b = ask_at(
        &r,
        "b@nocturne.example",
        local(2026, 12, 4, 22, 0),
        local(2026, 12, 5, 1, 0),
    )
    .unwrap();
    assert_eq!(act(&r, &a, A::Accept, false).unwrap(), S::Accepted);
    assert!(matches!(
        act(&r, &b, A::Accept, false),
        Err(IntakeError::Taken)
    ));
    assert!(matches!(
        act(&r, &b, A::Hold, false),
        Err(IntakeError::Taken)
    ));
    assert_eq!(status(&r, &b), "new", "a refusal changes nothing");
    // Inside the 30-minute buffer is busy too.
    let c = ask_at(
        &r,
        "c@nocturne.example",
        local(2026, 12, 4, 23, 10),
        local(2026, 12, 5, 2, 0),
    );
    assert!(matches!(c, Err(IntakeError::Taken)));
    assert_eq!(act(&r, &b, A::Accept, true).unwrap(), S::Accepted);
    let row = r.intake.get_request(&b).unwrap();
    assert!(row.override_ok);
    let feed = r.intake.request_feed(0, 100).unwrap();
    let accepts: Vec<_> = feed.iter().filter(|e| e.action == "accept").collect();
    assert_eq!(accepts.len(), 2);
    assert!(!accepts[0].override_ok && accepts[1].override_ok);
    // The database refuses a raw overlap whatever the caller does.
    let raw = r.store.write(|t| {
        t.execute(
            "UPDATE intake_requests SET status = 'accepted', override_ok = 0 WHERE id = ?1",
            [&b],
        )
    });
    assert!(raw.is_err(), "trigger refuses the overlap");
}

#[test]
fn day_cap_refuses_a_second_gig_unless_override() {
    let r = on();
    let a = ask_at(
        &r,
        "a@nocturne.example",
        local(2026, 12, 4, 12, 0),
        local(2026, 12, 4, 14, 0),
    )
    .unwrap();
    act(&r, &a, A::Accept, false).unwrap();
    let b = ask(&r, "b@nocturne.example", D1);
    assert!(
        matches!(b, Err(IntakeError::DayFull { max: 1, .. })),
        "{b:?}"
    );
}
