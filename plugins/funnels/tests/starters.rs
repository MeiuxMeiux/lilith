//! F8-08 starters: every file in templates/funnels parses, is in order and makes a
//! draft funnel whose capture step carries consent words.

use lilith_plugin_funnels::starter::{starter, STARTERS};
use lilith_plugin_funnels::{StepKind, VariantState};

use crate::common::rig;

#[test]
fn every_starter_parses_in_order_with_consent_on_capture() {
    assert_eq!(STARTERS.len(), 4);
    for (name, _) in STARTERS {
        let s = starter(name).unwrap_or_else(|e| panic!("{name}: {e}"));
        let kinds: Vec<StepKind> = s
            .steps
            .iter()
            .map(|t| StepKind::parse(&t.kind).unwrap())
            .collect();
        assert!(kinds.windows(2).all(|w| w[0] < w[1]), "{name} order");
        assert!(kinds.contains(&StepKind::Capture), "{name} has no capture");
        for t in &s.steps {
            assert!(!t.headline.is_empty(), "{name} headline");
            let capture = t.kind == "capture";
            assert_eq!(
                capture,
                !t.consent.is_empty(),
                "{name} consent only on capture"
            );
        }
    }
    assert!(starter("nope").is_err());
}

#[test]
fn a_starter_makes_a_draft_funnel_with_its_words() {
    let r = rig();
    for (i, (name, _)) in STARTERS.iter().enumerate() {
        let slug = format!("s{i}");
        let id = r.book.from_starter("owner", name, &slug, "").unwrap();
        let steps = r.book.steps(&id).unwrap();
        assert_eq!(steps.len(), starter(name).unwrap().steps.len());
        for st in steps {
            let vs = r.book.variants(&st.id).unwrap();
            assert_eq!(vs.len(), 1);
            assert_eq!(
                (vs[0].label.as_str(), vs[0].state),
                ("A", VariantState::Draft)
            );
            assert!(!r.book.copy(&vs[0].id).unwrap().headline.is_empty());
        }
    }
    let f = r.book.funnels().unwrap();
    assert_eq!(f.len(), 4);
    assert!(f.iter().all(|s| s.live == 0));
    assert!(
        r.book.from_starter("owner", "waitlist", "s0", "").is_err(),
        "slug taken"
    );
}

/// NIGHT-LILITH-10: the list starters' thank-you step tells a pending person what to do;
/// `download` (no thank-you step, link by mail) never carries the line.
#[test]
fn list_starters_say_check_your_mail_and_download_does_not() {
    const LINE: &str = "Check your mail and press Confirm to finish.";
    for (name, _) in STARTERS {
        let s = starter(name).unwrap();
        let thanks: Vec<&str> = s
            .steps
            .iter()
            .filter(|t| t.kind == "thank_you")
            .map(|t| t.text.as_str())
            .collect();
        let says = s.steps.iter().any(|t| t.text.contains(LINE));
        if *name == "download" {
            assert!(thanks.is_empty() && !says, "{name} promises a confirm mail");
        } else {
            assert!(
                thanks.len() == 1 && thanks[0].contains(LINE),
                "{name}: {thanks:?}"
            );
        }
    }
}
