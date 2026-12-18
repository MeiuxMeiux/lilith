//! The watch list: names checked before anything is written, pause stops fetching and
//! keeps every row, an earlier `since` reopens the backfill down to it.

mod common;

use common::{corpus, pace, rig, Mem, T0};
use lilith_plugin_dantalion::{Error, Step};

#[test]
fn bad_names_and_values_are_refused_before_writing() {
    let r = rig();
    let w = r.watches();
    for name in ["", "a", "no spaces", "semi;colon", &"x".repeat(33)] {
        assert!(
            matches!(w.add(name, T0, "mem", ""), Err(Error::Invalid(_))),
            "{name:?}"
        );
    }
    assert!(matches!(
        w.add("nocturne", -1, "mem", ""),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        w.add("nocturne", T0, "", ""),
        Err(Error::Invalid(_))
    ));
    assert!(w.list().unwrap().is_empty());
}

#[test]
fn pause_keeps_rows_and_stops_fetching_resume_continues() {
    let r = rig();
    r.watches().add("nocturne", T0, "mem", "launch").unwrap();
    let w = r.worker(pace(), Mem::new("mem", corpus("nocturne")));
    w.step().unwrap();
    let before = r.archive.count(None).unwrap();
    assert!(r.watches().pause("nocturne").unwrap());
    assert_eq!(w.step().unwrap(), Step::Idle);
    assert_eq!(r.archive.count(None).unwrap(), before, "rows kept");
    let l = r.watches().list().unwrap();
    assert!(l[0].paused && l[0].reason == "launch");
    assert!(r.watches().resume("nocturne").unwrap());
    w.run(100).unwrap();
    let l = r.watches().list().unwrap();
    assert_eq!(l[0].done, vec!["comment", "post"]);
    assert_eq!(l[0].items, 16);
    assert!(!r.watches().pause("unknown_one").unwrap());
}

#[test]
fn an_earlier_since_reopens_the_backfill_and_a_later_one_does_not() {
    let r = rig();
    r.watches().add("nocturne", T0 + 5 * 60, "mem", "").unwrap();
    let w = r.worker(pace(), Mem::new("mem", corpus("nocturne")));
    w.run(100).unwrap();
    assert_eq!(r.archive.count(None).unwrap(), 6);
    r.watches().add("nocturne", T0 + 8 * 60, "mem", "").unwrap();
    assert_eq!(w.step().unwrap(), Step::Idle, "later since: nothing to do");
    r.watches().add("nocturne", T0, "mem", "older too").unwrap();
    w.run(100).unwrap();
    assert_eq!(r.archive.count(None).unwrap(), 16);
    let l = r.watches().list().unwrap();
    assert_eq!((l[0].since, l[0].reason.as_str()), (T0, "older too"));
}
