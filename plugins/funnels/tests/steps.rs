//! Ordered steps: landing, capture, thank-you, download; never backwards, never twice.

use crate::common::rig;
use lilith_plugin_funnels::{Error, StepKind, VariantState};

#[test]
fn steps_come_back_in_order_and_kinds_never_go_backwards() {
    let r = rig();
    let (f, _) = r.launch();
    let a = "nocturne-admin";
    r.book.add_step(a, &f, StepKind::ThankYou).unwrap();
    for k in [StepKind::Landing, StepKind::ThankYou] {
        let e = r.book.add_step(a, &f, k).unwrap_err();
        assert!(matches!(e, Error::Invalid(_)), "{k:?}: {e}");
    }
    r.book.add_step(a, &f, StepKind::Download).unwrap();
    let kinds: Vec<_> = r
        .book
        .steps(&f)
        .unwrap()
        .iter()
        .map(|s| (s.pos, s.kind))
        .collect();
    assert_eq!(
        kinds,
        [
            (0, StepKind::Landing),
            (1, StepKind::Capture),
            (2, StepKind::ThankYou),
            (3, StepKind::Download)
        ]
    );
}

#[test]
fn slugs_are_unique_and_plain() {
    let r = rig();
    r.launch();
    let e = r
        .book
        .create_funnel("nocturne-admin", "launch", "Again")
        .unwrap_err();
    assert!(matches!(e, Error::Duplicate), "{e}");
    for bad in ["", "Has Caps", "a/b", &"x".repeat(65)] {
        assert!(
            r.book.create_funnel("nocturne-admin", bad, "T").is_err(),
            "{bad}"
        );
    }
}

#[test]
fn variants_start_as_drafts_and_edits_are_audited() {
    let r = rig();
    let (_, s) = r.launch();
    let v = r
        .book
        .add_variant("nocturne-admin", &s, "Plain", 50)
        .unwrap();
    assert!(r
        .book
        .add_variant("nocturne-admin", &s, "Heavy", 1001)
        .is_err());
    assert_eq!(r.book.variants(&s).unwrap()[0].state, VariantState::Draft);
    r.book
        .set_state("nocturne-admin", &v, VariantState::Live)
        .unwrap();
    assert_eq!(r.book.variants(&s).unwrap()[0].state, VariantState::Live);
    let gone = r
        .book
        .set_state("nocturne-admin", "nope", VariantState::Live);
    assert!(matches!(gone, Err(Error::NotFound)));
    let log = r.audit.lock().unwrap().join("\n");
    for action in [
        "funnels.create",
        "funnels.step",
        "funnels.variant",
        "funnels.state",
    ] {
        assert!(log.contains(action), "{action} not audited: {log}");
    }
}
