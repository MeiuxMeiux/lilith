//! The two owner overrides are separate questions: "too short" (`override_short`) never
//! answers "already booked" (`override_ok`), nor the other way round.

#[path = "request_rig/mod.rs"]
mod request_rig;

use lilith_plugin_intake::request::{Correction, ReqAction, ReqMove};
use lilith_plugin_intake::IntakeError;
use request_rig::{act, ask_at, local, on, HOUR, REQ};

const MIN4: i64 = 4 * HOUR;

fn four(per_day: u32) -> String {
    REQ.replace("\"max_hours\":12", "\"max_hours\":12,\"min_hours\":4")
        .replace("\"per_day\":1", &format!("\"per_day\":{per_day}"))
}

fn short<T: std::fmt::Debug>(r: Result<T, IntakeError>) {
    assert!(matches!(r, Err(IntakeError::TooShort { .. })), "{r:?}");
}

/// The day cap or the overlap: both say "already booked".
fn taken<T: std::fmt::Debug>(r: Result<T, IntakeError>) {
    assert!(
        matches!(r, Err(IntakeError::Taken | IntakeError::DayFull { .. })),
        "{r:?}"
    );
}

/// The owner overriding "too short" is still told about the other booking, and the other
/// way round: each override answers one question.
#[test]
fn overriding_the_minimum_does_not_hide_a_double_booking() {
    let r = on();
    let s = local(2026, 12, 12, 10, 0);
    let a = ask_at(&r, "a@nocturne.example", s, s + 3 * HOUR).unwrap();
    let b = ask_at(&r, "b@nocturne.example", s, s + 3 * HOUR).unwrap();
    r.save(&four(9));
    let mv = |id: &str, override_ok, override_short| {
        let m = ReqMove {
            actor: "owner",
            override_ok,
            override_short,
            ..ReqMove::default()
        };
        r.intake.act_request(id, ReqAction::Accept, &m)
    };
    mv(&a, false, true).unwrap();
    taken(mv(&b, false, false));
    taken(mv(&b, false, true));
    short(mv(&b, true, false));
    assert_eq!(request_rig::status(&r, &b), "new", "no refusal wrote");
    mv(&b, true, true).unwrap();
}

#[test]
fn a_correction_keeps_the_two_overrides_apart() {
    let r = on();
    r.save(&four(1));
    let (s, d2) = (local(2026, 12, 12, 10, 0), local(2026, 12, 19, 10, 0));
    let a = ask_at(&r, "a@nocturne.example", s, s + MIN4).unwrap();
    let b = ask_at(&r, "b@nocturne.example", d2, d2 + MIN4).unwrap();
    act(&r, &a, ReqAction::Accept, false).unwrap();
    act(&r, &b, ReqAction::Accept, false).unwrap();
    let fix = |override_ok, override_short| {
        let c = Correction {
            actor: "owner",
            start_ms: Some(s),
            end_ms: Some(s + 3 * HOUR),
            override_ok,
            override_short,
            undo_minutes: 5,
            ..Correction::default()
        };
        r.intake.correct(&b, &c)
    };
    taken(fix(false, false));
    taken(fix(false, true));
    short(fix(true, false));
    fix(true, true).unwrap();
}

/// The yes was for the new dates. The old ones may have been booked since, so undo asks
/// again, refuses without a trace, and works once they are free.
#[test]
fn undoing_an_overridden_change_never_double_books_the_old_dates() {
    let r = on();
    let (d1, d2) = (local(2026, 12, 12, 10, 0), local(2026, 12, 19, 10, 0));
    let a = ask_at(&r, "a@nocturne.example", d1, d1 + MIN4).unwrap();
    let b = ask_at(&r, "b@nocturne.example", d2, d2 + MIN4).unwrap();
    act(&r, &a, ReqAction::Accept, false).unwrap();
    act(&r, &b, ReqAction::Accept, false).unwrap();
    let c = Correction {
        actor: "owner",
        start_ms: Some(d2),
        end_ms: Some(d2 + MIN4),
        override_ok: true,
        undo_minutes: 5,
        ..Correction::default()
    };
    let moved = r.intake.correct(&a, &c).unwrap();
    let late = ask_at(&r, "late@nocturne.example", d1, d1 + MIN4).unwrap();
    act(&r, &late, ReqAction::Accept, false).unwrap();
    taken(r.intake.undo_change(&moved, "owner"));
    let st = |id: &str| request_rig::status(&r, id);
    assert_eq!([st(&a), st(&moved)], ["cancelled", "accepted"]);
    act(&r, &late, ReqAction::Cancel, false).unwrap();
    assert_eq!(r.intake.undo_change(&moved, "owner").unwrap(), a);
    assert_eq!([st(&a), st(&moved)], ["accepted", "cancelled"]);
}
