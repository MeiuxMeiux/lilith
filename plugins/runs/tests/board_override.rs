//! Overrides and the host requirements behind the checks gate.

mod common;

use common::*;
use lilith_plugin_runs::tx::Ask;
use lilith_plugin_runs::Error;

const SEEDS: [&str; 5] = [
    "waiver",
    "venue_member",
    "venue_waiver",
    "emergency",
    "pickup",
];

fn seat(g: &Rig, run: &str, dep: &str) -> String {
    let a = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    g.r.hold(run, "ana", &a).unwrap().id
}

#[test]
fn host_requirements_still_apply_after_checks() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run, "cy-kid1");
    for c in SEEDS {
        g.r.set_check(&s, c, true, "", "staff").unwrap();
    }
    assert!(
        matches!(g.r.confirm_checked(&s, "admin"), Err(Error::Gate(n)) if n.contains(&"waiver".to_string()))
    );
}

#[test]
fn override_needs_a_logged_reason() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run, "ed-kid1");
    assert!(matches!(
        g.r.override_checked(&s, "admin", "  short  "),
        Err(Error::Invalid(_))
    ));
    assert_eq!(g.r.seat(&s).unwrap().state, "held");
    let c =
        g.r.override_checked(&s, "admin", "verified in person")
            .unwrap();
    assert_eq!(c.state, "confirmed");
    let ev = g.r.seat_events(&s).unwrap();
    let last = ev.last().unwrap();
    assert_eq!(last.0, "override");
    assert!(
        last.3.contains("verified in person") && last.3.contains("checks: waiver"),
        "{last:?}"
    );
    assert_eq!(g.audit.lock().unwrap().last().unwrap().1, "runs.override");
}
