//! Capacity: never exceeded under concurrent holds; held counts as taken until it expires;
//! seed capacity 10, per-run override, crew may only lower it.

mod common;

use std::sync::atomic::Ordering;

use common::*;
use lilith_plugin_runs::tx::Ask;
use lilith_plugin_runs::Error;

fn ask(dep: &str) -> Ask {
    Ask {
        dependent: dep.into(),
        ..Ask::default()
    }
}

#[test]
fn concurrent_holds_never_pass_capacity() {
    let g = rig();
    let run = g.open_run();
    assert_eq!(g.r.seats_left(&run).unwrap(), (10, 10));
    let hs: Vec<_> = (0..30)
        .map(|i| {
            let (r, run) = (g.r.clone(), run.clone());
            std::thread::spawn(move || r.hold(&run, &format!("g{i}"), &ask(&format!("g{i}-kid1"))))
        })
        .collect();
    let res: Vec<_> = hs.into_iter().map(|h| h.join().unwrap()).collect();
    let won = res.iter().filter(|r| r.is_ok()).count();
    assert_eq!(won, 10, "{res:?}");
    assert!(res
        .iter()
        .filter_map(|r| r.as_ref().err())
        .all(|e| matches!(e, Error::Full)));
    assert_eq!(g.r.seats_left(&run).unwrap().0, 0);
}

#[test]
fn hold_expiry_frees_the_seat() {
    let g = rig();
    let run = g.open_run();
    g.r.set_config("seats", "1").unwrap();
    let s = g.r.hold(&run, "ana", &ask("ana-kid1")).unwrap();
    assert_eq!(s.state, "held");
    assert_eq!(s.hold_until, Some(NOW + 15 * 60_000));
    assert!(matches!(
        g.r.hold(&run, "bo", &ask("bo-kid1")),
        Err(Error::Full)
    ));
    g.set(NOW + 15 * 60_000);
    assert_eq!(
        g.r.seats_left(&run).unwrap().0,
        1,
        "an expired hold is not taken"
    );
    assert!(g.r.hold(&run, "bo", &ask("bo-kid1")).is_ok());
    assert_eq!(g.r.seat(&s.id).unwrap().state, "cancelled");
    assert!(matches!(g.r.confirm(&s.id, "ana"), Err(Error::State)));
}

#[test]
fn one_live_seat_per_dependent() {
    let g = rig();
    let run = g.open_run();
    g.r.hold(&run, "ana", &ask("ana-kid1")).unwrap();
    assert!(matches!(
        g.r.hold(&run, "ana", &ask("ana-kid1")),
        Err(Error::Duplicate)
    ));
}

#[test]
fn per_run_override_and_crew_only_lowers() {
    let g = rig();
    let run = g.open_run();
    g.r.edit_run(&run, &serde_json::from_str(r#"{"seats": 4}"#).unwrap())
        .unwrap();
    assert_eq!(g.r.seats_left(&run).unwrap(), (4, 4));
    g.crew.0.store(20, Ordering::SeqCst);
    assert_eq!(g.r.seats_left(&run).unwrap().1, 4, "crew never raises");
    g.crew.0.store(2, Ordering::SeqCst);
    assert_eq!(g.r.seats_left(&run).unwrap().1, 2, "crew lowers");
    g.r.hold(&run, "a", &ask("a-kid1")).unwrap();
    g.r.hold(&run, "b", &ask("b-kid1")).unwrap();
    assert!(matches!(
        g.r.hold(&run, "c", &ask("c-kid1")),
        Err(Error::Full)
    ));
}

#[test]
fn closed_runs_and_switch_refuse_holds() {
    let g = rig();
    let run = g.open_run();
    g.r.set_booking(false).unwrap();
    assert!(matches!(
        g.r.hold(&run, "a", &ask("a-kid1")),
        Err(Error::Closed)
    ));
    g.r.set_booking(true).unwrap();
    g.r.edit_run(&run, &serde_json::from_str(r#"{"open": false}"#).unwrap())
        .unwrap();
    assert!(matches!(
        g.r.hold(&run, "a", &ask("a-kid1")),
        Err(Error::Closed)
    ));
}
