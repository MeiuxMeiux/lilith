//! Stops (DD-08): a default change notifies every guardian of every future run without
//! an override, once each; a per-run change only that run; history is kept; a moved run
//! notifies by the same outbox (addendum §2).

#[path = "dayof_fix.rs"]
mod fix;

use fix::*;
use lilith_plugin_runs::moves::Move;
use lilith_plugin_runs::stops::StopIn;

fn stop(name: &str) -> StopIn {
    StopIn {
        name: name.into(),
        address: "1 Nocturne Way".into(),
        at_min: 15,
    }
}

/// Two open Sundays (12-13, 12-20): ana on the first, bob on the second, cara on both.
fn two(g: &Rig) -> (String, String) {
    g.r.set_booking(true).unwrap();
    let mut t = sunday(240);
    t.to_day = "2026-12-20".into();
    let id = g.r.add_template(&t).unwrap();
    let runs = g.r.generate(&id).unwrap();
    let e = serde_json::from_str(r#"{"open": true}"#).unwrap();
    for r in &runs {
        g.r.edit_run(r, &e).unwrap();
    }
    seat(g, &runs[0], "ana-kid1");
    seat(g, &runs[1], "bob-kid1");
    seat(g, &runs[0], "cara-kid1");
    seat(g, &runs[1], "cara-kid2");
    (runs[0].clone(), runs[1].clone())
}

#[test]
fn default_change_reaches_every_future_run_once_per_guardian() {
    let g = rig();
    let (a, b) = two(&g);
    let n = g.r.set_default_stop("admin", &stop("Main lot")).unwrap();
    assert_eq!(n.runs, vec![a.clone(), b.clone()]);
    assert_eq!(n.guardians, vec!["ana", "bob", "cara"]);
    let got = notices(&g);
    assert_eq!(got.len(), 3, "cara has two kids, one notice");
    assert!(got.iter().all(|x| x.0 == "*" && x.2 == "pickup.change"));
    assert_eq!(g.r.stop_for(&a).unwrap().unwrap().name, "Main lot");
}

#[test]
fn per_run_change_only_that_run_and_overrides_shield_it() {
    let g = rig();
    let (a, b) = two(&g);
    let n =
        g.r.set_run_stop(&b, "admin", Some(&stop("Side gate")))
            .unwrap();
    assert_eq!(n.guardians, vec!["bob", "cara"]);
    let n = g.r.set_default_stop("admin", &stop("Main lot")).unwrap();
    assert_eq!(n.runs, vec![a.clone()], "the overridden run is not touched");
    assert_eq!(n.guardians, vec!["ana", "cara"]);
    assert_eq!(g.r.stop_for(&b).unwrap().unwrap().name, "Side gate");
    assert_eq!(notices(&g).len(), 4);
    // Back to the default: a change for that run's guardians; history kept.
    let n = g.r.set_run_stop(&b, "admin", None).unwrap();
    assert_eq!(n.guardians, vec!["bob", "cara"]);
    assert_eq!(g.r.stop_for(&b).unwrap().unwrap().name, "Main lot");
    let h = g.r.stop_history(Some(&b)).unwrap();
    assert_eq!(h.len(), 2);
    assert!(h[0].cleared && h[1].name == "Side gate");
    g.r.set_default_stop("admin", &stop("North lot")).unwrap();
    assert_eq!(g.r.stop_history(None).unwrap().len(), 2);
}

#[test]
fn past_runs_are_not_notified_and_bad_input_is_refused() {
    let g = rig();
    let (_a, b) = two(&g);
    g.set(NOW + 6 * DAY); // after the first Sunday
    let n = g.r.set_default_stop("admin", &stop("Main lot")).unwrap();
    assert_eq!(n.runs, vec![b]);
    assert_eq!(n.guardians, vec!["bob", "cara"]);
    assert!(g.r.set_default_stop("admin", &stop("")).is_err());
    assert!(g.r.set_run_stop("nope", "admin", Some(&stop("X"))).is_err());
}

#[test]
fn a_moved_run_notifies_by_the_same_outbox() {
    let g = rig();
    let (a, _b) = two(&g);
    let m = Move {
        block_min: Some(180),
        ..Move::default()
    };
    g.r.move_run(&a, &m, true).unwrap();
    let got = notices(&g);
    assert_eq!(got.len(), 2);
    assert!(got.iter().all(|x| x.2 == "run.moved"));
}
