//! BK-06 corrections (S11): reschedule and edit supersede the row (old cancelled, new
//! takes its status), a clash is refused without a trace unless overridden, undo
//! restores inside its window and is refused after, and every step leaves a trail.

mod request_rig;

use lilith_plugin_intake::request::{Correction, ReqAction as A};
use lilith_plugin_intake::IntakeError;
use request_rig::{act, ask, details, local, on, status, HOUR};
use serde_json::json;

const D1: (i16, i8, i8) = (2026, 12, 4);
const D2: (i16, i8, i8) = (2026, 12, 5);

fn fix<'a>(start: i64, undo: i64) -> Correction<'a> {
    Correction {
        actor: "nocturne-admin",
        note: "client asked",
        start_ms: Some(start),
        end_ms: Some(start + 3 * HOUR),
        undo_minutes: undo,
        ..Correction::default()
    }
}

#[test]
fn reschedule_supersedes_and_keeps_status() {
    let r = on();
    let a = ask(&r, "a@nocturne.example", D1).unwrap();
    act(&r, &a, A::Accept, false).unwrap();
    let b = r
        .intake
        .correct(&a, &fix(local(2026, 12, 5, 19, 0), 30))
        .unwrap();
    assert_eq!(status(&r, &a), "cancelled");
    assert_eq!(status(&r, &b), "accepted");
    let nb = r.intake.get_request(&b).unwrap();
    assert_eq!(nb.source, format!("change:{a}"));
    let ch = r.intake.changes(&b).unwrap();
    assert_eq!(ch.len(), 1);
    assert_eq!(
        (ch[0].kind.as_str(), ch[0].prior.as_str()),
        ("reschedule", "accepted")
    );
    let fields: Vec<&str> = ch[0].lines.iter().map(|l| l.field.as_str()).collect();
    assert_eq!(fields, ["start", "end"]);
    let la = r.intake.request_log(&a).unwrap();
    assert_eq!(la.last().map(|e| e.action.as_str()), Some("reschedule"));
}

#[test]
fn edit_details_only_is_an_edit() {
    let r = on();
    let a = ask(&r, "a@nocturne.example", D1).unwrap();
    let mut d = details();
    d.insert("venue".into(), json!("Nocturne Annex"));
    let c = Correction {
        actor: "nocturne-admin",
        details: Some(d),
        ..Correction::default()
    };
    let b = r.intake.correct(&a, &c).unwrap();
    assert_eq!(status(&r, &b), "new");
    let ch = r.intake.changes(&a).unwrap();
    assert_eq!(ch[0].kind, "edit");
    assert_eq!(ch[0].lines.len(), 1);
    assert_eq!(ch[0].lines[0].to, "Nocturne Annex");
    let same = Correction {
        actor: "nocturne-admin",
        ..Correction::default()
    };
    assert!(matches!(
        r.intake.correct(&b, &same),
        Err(IntakeError::Invalid(_))
    ));
}

#[test]
fn clash_is_refused_without_a_trace_unless_overridden() {
    let r = on();
    let a = ask(&r, "a@nocturne.example", D1).unwrap();
    act(&r, &a, A::Accept, false).unwrap();
    let b = ask(&r, "b@nocturne.example", D2).unwrap();
    act(&r, &b, A::Accept, false).unwrap();
    let log_before = r.intake.request_log(&a).unwrap().len();
    let onto = fix(local(2026, 12, 5, 20, 0), 30);
    assert!(matches!(
        r.intake.correct(&a, &onto),
        Err(IntakeError::DayFull { .. })
    ));
    assert_eq!(status(&r, &a), "accepted");
    assert_eq!(r.intake.request_log(&a).unwrap().len(), log_before);
    assert!(r.intake.changes(&a).unwrap().is_empty());
    let forced = Correction {
        override_ok: true,
        ..onto
    };
    let c = r.intake.correct(&a, &forced).unwrap();
    assert_eq!(status(&r, &c), "accepted");
    assert!(r.intake.request_log(&c).unwrap()[0].override_ok);
}

#[test]
fn undo_inside_window_restores_after_window_refused() {
    let r = on();
    let a = ask(&r, "a@nocturne.example", D1).unwrap();
    act(&r, &a, A::Hold, false).unwrap();
    let b = r
        .intake
        .correct(&a, &fix(local(2026, 12, 5, 19, 0), 30))
        .unwrap();
    r.advance(29 * 60_000);
    assert_eq!(r.intake.undo_change(&b, "nocturne-admin").unwrap(), a);
    assert_eq!(status(&r, &a), "held");
    assert_eq!(status(&r, &b), "cancelled");
    let ch = r.intake.changes(&a).unwrap();
    assert_eq!(ch.last().map(|c| c.kind.as_str()), Some("undo"));
    assert!(
        r.intake.undo_change(&b, "nocturne-admin").is_err(),
        "undo once"
    );

    let c = r
        .intake
        .correct(&a, &fix(local(2026, 12, 6, 19, 0), 30))
        .unwrap();
    r.advance(30 * 60_000);
    assert!(matches!(
        r.intake.undo_change(&c, "nocturne-admin"),
        Err(IntakeError::Invalid(_))
    ));
    assert_eq!(status(&r, &c), "held");
    let none = r
        .intake
        .correct(&c, &fix(local(2026, 12, 9, 19, 0), 0))
        .unwrap();
    assert!(
        r.intake.undo_change(&none, "nocturne-admin").is_err(),
        "0 = no undo"
    );
}
