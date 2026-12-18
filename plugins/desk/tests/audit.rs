//! W4-09: an audit refusal rolls the move back (change + log + audit commit together),
//! and every transition names a desk.* permission registered in plugin.toml.
mod common;

use common::*;
use lilith_plugin_desk::{Action, Error, Kind, State, TRANSITIONS};
use std::sync::atomic::Ordering;

#[test]
fn audit_refusal_rolls_the_move_back() {
    let r = rig("flow_audit");
    let s = r.desk.pitch(WRITER, Kind::Opinion, "Take").unwrap();
    r.audit_fails.store(true, Ordering::SeqCst);
    let e = r.desk.act(ED, &s.id, Action::Accept, "").unwrap_err();
    assert!(matches!(e, Error::Audit(_)), "{e}");
    assert_eq!(r.desk.get(ED, &s.id).unwrap().state, State::Pitch);
    assert_eq!(r.count("desk_transitions"), 1);
}

#[test]
fn every_transition_perm_is_registered() {
    let manifest = include_str!("../plugin.toml");
    for t in TRANSITIONS {
        assert!(t.perm.starts_with("desk."), "{t:?}");
        assert!(
            manifest.contains(&format!("id = \"{}\"", t.perm)),
            "{} not in plugin.toml",
            t.perm
        );
    }
    for (_, p) in [
        ("view", "desk.view"),
        ("write", "desk.write"),
        ("review", "desk.review"),
    ] {
        assert!(manifest.contains(&format!("id = \"{p}\"")));
    }
}
