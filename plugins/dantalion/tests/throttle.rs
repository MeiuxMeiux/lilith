//! W7-01 acceptance: the polite gap holds between any two requests to one source, also
//! across a restart (the last-asked stamp is stored); a failing source backs its own
//! cursors off while another source's watch carries on.

mod common;

use common::{corpus, pace, rig, Mem, T0};
use lilith_plugin_dantalion::{Pace, Step};

#[test]
fn requests_to_one_source_keep_the_gap_even_after_a_restart() {
    let r = rig();
    r.watches().add("nocturne", T0, "mem", "").unwrap();
    let src = Mem::new("mem", corpus("nocturne"));
    let w = r.worker(pace(), src.clone());
    let mut at = Vec::new();
    for _ in 0..3 {
        assert!(matches!(w.step().unwrap(), Step::Fetched { .. }));
        at.push(r.now());
    }
    assert!(at.windows(2).all(|p| p[1] - p[0] >= 1_000), "{at:?}");
    assert_eq!(
        r.slept.lock().unwrap().len(),
        2,
        "first request had no one to wait for"
    );

    // Restart: a new worker must still wait out the stored stamp.
    r.slept.lock().unwrap().clear();
    r.advance(300);
    let again = r.worker(pace(), src);
    assert!(matches!(again.step().unwrap(), Step::Fetched { .. }));
    assert_eq!(*r.slept.lock().unwrap(), vec![700]);
}

#[test]
fn no_wait_once_the_gap_has_passed() {
    let r = rig();
    r.watches().add("nocturne", T0, "mem", "").unwrap();
    let w = r.worker(pace(), Mem::new("mem", corpus("nocturne")));
    w.step().unwrap();
    r.advance(5_000);
    w.step().unwrap();
    assert!(r.slept.lock().unwrap().is_empty());
}

#[test]
fn a_dead_source_backs_off_and_does_not_stop_other_watches() {
    let r = rig();
    r.watches().add("nocturne", T0, "dead", "").unwrap();
    r.watches().add("moths", T0, "mem", "").unwrap();
    let dead = Mem::new("dead", vec![]);
    *dead.fail.lock().unwrap() = Some("connect refused".into());
    let healthy = Mem::new("mem", corpus("moths"));
    let w = r.worker(pace(), dead.clone()).with_source(healthy);
    let steps = w.run(100).unwrap();
    let failed = steps
        .iter()
        .filter(|s| matches!(s, Step::Failed { .. }))
        .count();
    assert_eq!(
        failed, 2,
        "one failure per dead cursor, then they wait: {steps:?}"
    );
    assert_eq!(
        r.archive.count(Some("moths")).unwrap(),
        16,
        "the healthy watch finished"
    );
    let list = r.watches().list().unwrap();
    let n = list.iter().find(|w| w.community == "nocturne").unwrap();
    assert!(n.last_error.contains("connect refused"), "{n:?}");

    // Backoff doubles: due again after 60 s, then 120 s.
    r.advance(60_000);
    assert_eq!(w.run(100).unwrap().len(), 2);
    r.advance(60_000);
    assert_eq!(w.step().unwrap(), Step::Idle, "second wait is 120 s");
    *dead.fail.lock().unwrap() = None;
    r.advance(60_000);
    assert!(w
        .run(100)
        .unwrap()
        .iter()
        .all(|s| matches!(s, Step::Fetched { .. })));
}

#[test]
fn a_watch_naming_an_unregistered_source_fails_alone() {
    let r = rig();
    r.watches().add("nocturne", T0, "nowhere", "").unwrap();
    let w = r.worker(Pace::default(), Mem::new("mem", vec![]));
    match w.step().unwrap() {
        Step::Failed { error, .. } => assert!(error.contains("unknown source nowhere")),
        s => panic!("{s:?}"),
    }
}
