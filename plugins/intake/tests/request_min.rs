//! `requests.min_hours`: exactly the minimum passes, one millisecond less does not, on
//! submit, hold, accept and correct; it counts real hours across midnight and a clock
//! change; the owner may override; 0 or a missing key means no minimum.

#[path = "request_rig/mod.rs"]
mod request_rig;

use lilith_plugin_intake::request::{req_rules_from, Correction, ReqAction, ReqMove, ReqStatus};
use lilith_plugin_intake::IntakeError;
use request_rig::{act, ask_at, local, on, Rig, HOUR, REQ};

const MIN4: i64 = 4 * HOUR;

fn four(r: &Rig) {
    r.save(&REQ.replace("\"max_hours\":12", "\"max_hours\":12,\"min_hours\":4"));
}

fn short<T: std::fmt::Debug>(r: Result<T, IntakeError>) {
    assert!(
        matches!(r, Err(IntakeError::TooShort { min_ms: MIN4 })),
        "{r:?}"
    );
}

#[test]
fn exactly_four_hours_passes_and_just_under_does_not() {
    let r = on();
    four(&r);
    let s = local(2026, 12, 12, 10, 0);
    short(ask_at(&r, "a@nocturne.example", s, s + MIN4 - 1));
    short(ask_at(&r, "a@nocturne.example", s, s + 3 * HOUR));
    ask_at(&r, "a@nocturne.example", s, s + MIN4).unwrap();
}

#[test]
fn midnight_and_the_clock_change_count_real_hours() {
    let r = on();
    four(&r);
    let (a, b) = (local(2026, 12, 12, 22, 0), local(2026, 12, 13, 2, 0));
    short(ask_at(&r, "a@nocturne.example", a, b - 60_000));
    ask_at(&r, "a@nocturne.example", a, b).unwrap();
    // 2027-03-14 skips 02:00-03:00 in New York: 23:00 to 03:00 is three real hours.
    let (a, b) = (local(2027, 3, 13, 23, 0), local(2027, 3, 14, 3, 0));
    short(ask_at(&r, "b@nocturne.example", a, b));
}

#[test]
fn a_short_lead_from_before_needs_the_override_and_a_fix_cannot_shorten() {
    let r = on();
    let s = local(2026, 12, 12, 10, 0);
    let id = ask_at(&r, "a@nocturne.example", s, s + 3 * HOUR).unwrap();
    four(&r);
    short(act(&r, &id, ReqAction::Hold, false));
    short(act(&r, &id, ReqAction::Accept, false));
    short(act(&r, &id, ReqAction::Hold, true));
    let known = ReqMove {
        actor: "owner",
        override_short: true,
        ..ReqMove::default()
    };
    let held = r.intake.act_request(&id, ReqAction::Hold, &known);
    assert_eq!(held.unwrap(), ReqStatus::Held);
    act(&r, &id, ReqAction::Note, false).unwrap();
    let s = local(2026, 12, 19, 10, 0);
    let id = ask_at(&r, "b@nocturne.example", s, s + MIN4).unwrap();
    let c = |end, override_short| Correction {
        actor: "owner",
        end_ms: Some(end),
        override_short,
        ..Correction::default()
    };
    short(r.intake.correct(&id, &c(s + MIN4 - 1, false)));
    r.intake.correct(&id, &c(s + 3 * HOUR, true)).unwrap();
}

#[test]
fn no_key_or_zero_is_no_minimum_and_it_never_passes_the_maximum() {
    let r = on();
    let s = local(2026, 12, 12, 10, 0);
    ask_at(&r, "a@nocturne.example", s, s + HOUR).unwrap();
    let min = |j: &str| req_rules_from(Some(&format!("{{\"requests\":{j}}}"))).min_ms;
    assert_eq!(min(r#"{"min_hours":0}"#), 0);
    assert_eq!(
        min(r#"{"min_hours":25}"#),
        0,
        "out of range keeps the default"
    );
    assert_eq!(min(r#"{"min_hours":9,"max_hours":6}"#), 6 * HOUR);
}
