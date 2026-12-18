//! W7-02 acceptance (library): a rerun costs $0 (cached rows, labeller not asked), a
//! human label outranks a model label, paid labellers stop at the budget, every bucket
//! names its rows and flags small samples, reports carry query + row count and only
//! hashed authors (buckets and reports: tests/aggregate.rs).

mod common;

use std::sync::atomic::{AtomicUsize, Ordering};

use common::seed::seeded;
use lilith_plugin_dantalion::label::{effective, human, pass};
use lilith_plugin_dantalion::{ItemRow, Label, Labeller, Lexicon};

struct Paid(AtomicUsize);
impl Labeller for Paid {
    fn id(&self) -> &str {
        "paid"
    }
    fn model(&self) -> &str {
        "big-1"
    }
    fn label(&self, _: &ItemRow, _: &str) -> Result<(Label, i64), String> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Ok((Label::Neu, 400))
    }
}

#[test]
fn rerun_costs_nothing_and_budget_holds_paid_labellers() {
    let (r, es) = seeded();
    let e = es.get("lantern").unwrap().unwrap();
    let items = es.items(&e, None).unwrap();
    assert_eq!(items.len(), 5);
    let first = pass(&r.archive, "lantern", &items, &Lexicon, 0).unwrap();
    assert_eq!(
        (first.labelled, first.cached, first.spent_micros),
        (5, 0, 0)
    );
    let again = pass(&r.archive, "lantern", &items, &Lexicon, 0).unwrap();
    assert_eq!(
        (again.labelled, again.cached),
        (0, 5),
        "rerun = cache hits only"
    );
    let paid = Paid(AtomicUsize::new(0));
    let p = pass(&r.archive, "lantern", &items, &paid, 0).unwrap();
    assert!(
        p.stopped_at_budget && p.labelled == 0,
        "$0 budget holds paid calls"
    );
    let p = pass(&r.archive, "lantern", &items, &paid, 1_000).unwrap();
    assert_eq!((p.labelled, p.spent_micros), (2, 800));
    let calls = paid.0.load(Ordering::SeqCst);
    pass(&r.archive, "lantern", &items[..2], &paid, 1_000).unwrap();
    assert_eq!(
        paid.0.load(Ordering::SeqCst),
        calls,
        "cached: not asked again"
    );
}

#[test]
fn human_label_outranks_model_label() {
    let (r, es) = seeded();
    let e = es.get("lantern").unwrap().unwrap();
    pass(
        &r.archive,
        "lantern",
        &es.items(&e, None).unwrap(),
        &Lexicon,
        0,
    )
    .unwrap();
    assert_eq!(
        effective(&r.archive, "lantern").unwrap()["p4"],
        (Label::Neg, false)
    );
    human(&r.archive, "p4", "lantern", "m1", Label::Pos).unwrap();
    r.advance(1);
    pass(
        &r.archive,
        "lantern",
        &es.items(&e, None).unwrap(),
        &Lexicon,
        0,
    )
    .unwrap();
    assert_eq!(
        effective(&r.archive, "lantern").unwrap()["p4"],
        (Label::Pos, true)
    );
    assert!(human(&r.archive, "nope", "lantern", "m1", Label::Pos).is_err());
}
