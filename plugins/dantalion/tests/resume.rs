//! W7-01 acceptance: a backfill killed mid-way resumes from the last landed page (the
//! cursor commits with the page), refetches nothing already landed, and ends with every
//! item exactly once.

mod common;

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::Ordering;

use common::{corpus, pace, rig, Mem, T0};
use lilith_plugin_dantalion::{Kind, Step};

#[test]
fn a_killed_backfill_resumes_where_the_last_page_landed() {
    let r = rig();
    r.watches()
        .add("nocturne", T0, "mem", "launch week")
        .unwrap();
    let first = Mem::new("mem", corpus("nocturne"));
    first.panic_at.store(4, Ordering::SeqCst);
    let w = r.worker(pace(), first.clone());
    let killed = catch_unwind(AssertUnwindSafe(|| w.run(100)));
    assert!(killed.is_err(), "the fourth request kills the worker");
    let landed = r.archive.count(Some("nocturne")).unwrap();
    // Comments first (6 = a page of 4 + a short page: pass done), then one post page.
    assert_eq!(landed, 10, "three pages landed before the kill");

    // A new worker (a restart) over the same store and a healthy source.
    let second = Mem::new("mem", corpus("nocturne"));
    let steps = r.worker(pace(), second.clone()).run(100).unwrap();
    assert!(
        steps.iter().all(|s| matches!(s, Step::Fetched { .. })),
        "{steps:?}"
    );
    let asked = second.asked.lock().unwrap().clone();
    let first_post = asked.iter().find(|(k, _)| *k == Kind::Post).unwrap();
    assert!(
        first_post.1.is_some(),
        "resumed below the saved cursor, not from the top"
    );
    assert_eq!(
        r.archive.count(Some("nocturne")).unwrap(),
        16,
        "10 posts + 6 comments"
    );
    let per_id = "SELECT count(*) FROM dantalion_items GROUP BY id HAVING count(*) > 1";
    let dupes = r.store.read(|c| c.all::<(i64,)>(per_id, ())).unwrap();
    assert!(dupes.is_empty(), "every item exactly once");
}

#[test]
fn a_finished_pass_rests_then_a_new_pass_takes_only_newer_items() {
    let r = rig();
    r.watches().add("nocturne", T0, "mem", "").unwrap();
    let src = Mem::new("mem", corpus("nocturne"));
    let w = r.worker(pace(), src.clone());
    w.run(100).unwrap();
    assert_eq!(w.step().unwrap(), Step::Idle, "resting until refresh");
    src.items.lock().unwrap().push(common::post(50, "nocturne"));
    r.advance(pace().refresh_ms);
    src.asked.lock().unwrap().clear();
    let steps = w.run(100).unwrap();
    let got: usize = steps
        .iter()
        .map(|s| match s {
            Step::Fetched { items, .. } => *items,
            _ => 0,
        })
        .sum();
    assert_eq!(got, 1, "the new pass stops at the old head: {steps:?}");
    assert_eq!(r.archive.count(None).unwrap(), 17);
}

#[test]
fn items_older_than_since_are_never_asked_for() {
    let r = rig();
    r.watches().add("nocturne", T0 + 5 * 60, "mem", "").unwrap();
    let w = r.worker(pace(), Mem::new("mem", corpus("nocturne")));
    w.run(100).unwrap();
    let oldest = "SELECT min(created_at) FROM dantalion_items";
    let (min,) = r.store.read(|c| c.one::<(i64,)>(oldest, ())).unwrap();
    assert!(min > T0 + 5 * 60, "floor is exclusive");
    assert_eq!(
        r.archive.count(None).unwrap(),
        5 + 1,
        "posts 6..10, comment 6"
    );
}
