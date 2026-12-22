//! `Runs::with_busy`: a run is never generated, moved or opened over time another booker
//! holds; a refused season writes nothing; runs that already exist still regenerate.

mod common;

use std::sync::{Arc, Mutex};

use common::{rig, sunday, DAY, HOUR};
use lilith_plugin_runs::moves::Move;
use lilith_plugin_runs::run::Edit;
use lilith_plugin_runs::{Error, Runs};

/// 2026-12-13 11:00 New York.
const START: i64 = 1_797_177_600_000;

type Span = Arc<Mutex<Option<(i64, i64)>>>;

fn guarded(r: &Runs) -> (Runs, Span) {
    let span: Span = Arc::default();
    let s = span.clone();
    let busy = move |a, b| s.lock().unwrap().is_some_and(|(x, y)| x < b && a < y);
    (r.clone().with_busy(Arc::new(busy)), span)
}

fn over<T: std::fmt::Debug>(r: Result<T, Error>, day: &str) {
    assert!(matches!(&r, Err(Error::Overlap(d)) if d == day), "{r:?}");
}

#[test]
fn one_taken_day_generates_nothing_and_touching_ends_are_free() {
    let g = rig();
    let (r, span) = guarded(&g.r);
    let mut t = sunday(240);
    t.to_day = "2026-12-27".into();
    let id = r.add_template(&t).unwrap();
    let second = START + 7 * DAY;
    *span.lock().unwrap() = Some((second + 4 * HOUR - 1, second + 9 * HOUR));
    over(r.generate(&id), "2026-12-20");
    assert!(r.runs(0, i64::MAX).unwrap().is_empty(), "nothing written");
    *span.lock().unwrap() = Some((second + 4 * HOUR, second + 9 * HOUR));
    assert_eq!(r.generate(&id).unwrap().len(), 3, "back to back");
    *span.lock().unwrap() = Some((second, second + HOUR));
    assert!(r.generate(&id).unwrap().is_empty(), "existing runs stay");
}

#[test]
fn a_move_and_an_opening_ask_too() {
    let g = rig();
    let (r, span) = guarded(&g.r);
    let id = r.add_template(&sunday(240)).unwrap();
    let run = r.generate(&id).unwrap()[0].clone();
    assert_eq!(r.run(&run).unwrap().starts_ms, START);
    *span.lock().unwrap() = Some((START + 5 * HOUR, START + 9 * HOUR));
    let m = |start_min| Move {
        start_min: Some(start_min),
        ..Move::default()
    };
    over(r.move_run(&run, &m(12 * 60 + 1), false), "2026-12-13");
    over(r.move_run(&run, &m(12 * 60 + 1), true), "2026-12-13");
    over(r.bulk_edit(&id, 0, &m(13 * 60), true), "2026-12-13");
    assert_eq!(r.run(&run).unwrap().starts_ms, START, "not moved");
    r.move_run(&run, &m(12 * 60), true).unwrap();
    let open = |o| Edit {
        open: Some(o),
        ..Edit::default()
    };
    r.edit_run(&run, &open(true)).unwrap();
    r.edit_run(&run, &open(false)).unwrap();
    *span.lock().unwrap() = Some((START, START + 9 * HOUR));
    over(r.edit_run(&run, &open(true)), "2026-12-13");
    assert!(!r.run(&run).unwrap().open);
}
