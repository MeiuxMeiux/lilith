//! BK-09 booking setup, the store half: request-confirm by default, the settings
//! `booking` object when it resolves, one-tap switches only to listed alternatives,
//! undo appends the previous setup again, the audit runs in the move's transaction,
//! and `intake_setup` is append-only.

mod common;

use std::cell::RefCell;

use common::rig;
use lilith_plugin_intake::engine::preset::Product;
use lilith_plugin_intake::request::SetupAudit;
use lilith_plugin_intake::IntakeError;

const CHARTER: &str = r#"{"tz":"Europe/Lisbon","booking":{"preset":"charter-hourly",
  "rules":{"rate_cents_per_hour":20000,"zone":"America/New_York"}}}"#;

fn rows(r: &common::Rig) -> i64 {
    let q = "SELECT COUNT(*) FROM intake_setup";
    r.store.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
}

#[test]
fn default_is_request_confirm_with_alternatives_and_no_trail() {
    let r = rig();
    let v = r.intake.setup_view().unwrap();
    assert_eq!(v.current.id, "request-confirm");
    assert!(v.current.sentence.starts_with("People ask for a date"));
    let alts: Vec<_> = v.alternatives.iter().map(|c| c.id.as_str()).collect();
    assert_eq!(alts, ["charter-hourly", "appointment-slots", "group-party"]);
    assert!(v.alternatives.iter().all(|c| !c.sentence.contains('{')));
    assert!(v.history.is_empty() && !v.can_undo);
}

#[test]
fn settings_booking_object_is_the_base_and_a_bad_one_falls_back() {
    let r = rig();
    r.save(CHARTER);
    let v = r.intake.setup_view().unwrap();
    assert_eq!(v.current.id, "charter-hourly");
    assert!(
        v.current.sentence.contains("$200"),
        "{}",
        v.current.sentence
    );
    assert_eq!(v.zone, "America/New_York", "the preset zone wins");
    r.save(r#"{"tz":"Europe/Lisbon","booking":{"preset":"no-such"}}"#);
    let v = r.intake.setup_view().unwrap();
    assert_eq!(
        (v.current.id.as_str(), v.zone.as_str()),
        ("request-confirm", "Europe/Lisbon")
    );
}

#[test]
fn switch_takes_only_a_listed_alternative_and_audits_in_the_tx() {
    let r = rig();
    let seen = RefCell::new(Vec::<String>::new());
    let audit: &SetupAudit<'_> = &|_c, p: &Product| {
        seen.borrow_mut().push(p.preset.clone());
        Ok(())
    };
    let e = r
        .intake
        .switch_setup("rental-days", "nocturne-admin", audit);
    assert!(matches!(e, Err(IntakeError::Invalid(_))), "{e:?}");
    assert!(
        r.intake.switch_setup("group-party", " ", audit).is_err(),
        "actor"
    );
    assert_eq!((rows(&r), seen.borrow().len()), (0, 0));
    let cur = r
        .intake
        .switch_setup("group-party", "nocturne-admin", audit)
        .unwrap();
    assert_eq!(cur.id, "group-party");
    assert_eq!(r.intake.setup().unwrap().preset, "group-party");
    assert_eq!(*seen.borrow(), ["group-party"]);
    let v = r.intake.setup_view().unwrap();
    assert_eq!(v.history.len(), 1);
    assert_eq!(
        (v.history[0].kind.as_str(), v.history[0].title.as_str()),
        ("switch", "Group bookings")
    );
    assert_eq!(v.history[0].actor, "nocturne-admin");
    assert!(v.can_undo);
    let failing: &SetupAudit<'_> = &|c, _p| c.execute("INSERT INTO nope VALUES (1)", []).map(drop);
    assert!(r
        .intake
        .switch_setup("charter-hourly", "nocturne-admin", failing)
        .is_err());
    assert_eq!(rows(&r), 1, "a failed audit rolls the row back");
}

#[test]
fn undo_appends_the_previous_setup_and_the_table_is_append_only() {
    let r = rig();
    let ok: &SetupAudit<'_> = &|_c, _p| Ok(());
    let e = r.intake.undo_setup("nocturne-admin", ok);
    assert!(
        matches!(e, Err(IntakeError::Invalid(_))),
        "nothing to undo: {e:?}"
    );
    r.intake
        .switch_setup("charter-hourly", "nocturne-admin", ok)
        .unwrap();
    r.intake
        .switch_setup("seat-runs", "nocturne-admin", ok)
        .unwrap();
    assert_eq!(
        r.intake.undo_setup("nocturne-admin", ok).unwrap().id,
        "charter-hourly"
    );
    assert_eq!(
        r.intake.undo_setup("nocturne-admin", ok).unwrap().id,
        "seat-runs",
        "undo of undo"
    );
    let h = r.intake.setup_view().unwrap().history;
    let kinds: Vec<_> = h.iter().map(|s| s.kind.as_str()).collect();
    assert_eq!(
        kinds,
        ["undo", "undo", "switch", "switch"],
        "newest first, nothing rewritten"
    );
    let up = r
        .store
        .write(|c| c.execute("UPDATE intake_setup SET preset = 'x'", []));
    assert!(up.is_err(), "rows are never rewritten");
    let q =
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'trigger' AND tbl_name = 'intake_setup'";
    assert_eq!(
        r.store.read(|c| c.one::<(i64,)>(q, [])).unwrap().0,
        2,
        "no update, no delete"
    );
    assert_eq!(rows(&r), 4);
}
