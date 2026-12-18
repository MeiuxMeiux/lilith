//! Sticky assignment: a keyed hash of the first-party id, live variants only, weights
//! honoured. The visitor id is never stored.

use crate::common::rig;
use lilith_plugin_funnels::VariantState;

fn visitor(i: usize) -> String {
    format!("fp-nocturne-{i:06}")
}

#[test]
fn a_visitor_keeps_their_variant() {
    let r = rig();
    let (_, s) = r.launch();
    r.live(&s, "A", 50);
    r.live(&s, "B", 50);
    for i in 0..200 {
        let first = r.book.assign(&s, &visitor(i)).unwrap().unwrap();
        let again = r.book.assign(&s, &visitor(i)).unwrap().unwrap();
        assert_eq!(first.id, again.id);
    }
}

#[test]
fn weights_split_the_traffic() {
    let r = rig();
    let (_, s) = r.launch();
    let a = r.live(&s, "A", 75);
    r.live(&s, "B", 25);
    let n = 4000;
    let hits = (0..n)
        .filter(|&i| r.book.assign(&s, &visitor(i)).unwrap().unwrap().id == a)
        .count();
    let share = hits as f64 / n as f64;
    assert!((0.72..0.78).contains(&share), "A share {share}");
}

#[test]
fn drafts_and_zero_weights_are_never_assigned() {
    let r = rig();
    let (_, s) = r.launch();
    assert!(
        r.book.assign(&s, &visitor(1)).unwrap().is_none(),
        "nothing live"
    );
    r.book
        .add_variant("nocturne-admin", &s, "Draft", 100)
        .unwrap();
    r.live(&s, "Zero", 0);
    let only = r.live(&s, "Only", 10);
    for i in 0..100 {
        assert_eq!(r.book.assign(&s, &visitor(i)).unwrap().unwrap().id, only);
    }
    r.book
        .set_state("nocturne-admin", &only, VariantState::Draft)
        .unwrap();
    assert!(r.book.assign(&s, &visitor(1)).unwrap().is_none());
}

#[test]
fn the_first_party_id_is_bounded_and_not_stored() {
    let r = rig();
    let (_, s) = r.launch();
    r.live(&s, "A", 1);
    assert!(r.book.assign(&s, "short").is_err());
    assert!(r.book.assign(&s, &"x".repeat(129)).is_err());
    r.book.assign(&s, "fp-nocturne-keepout").unwrap();
    let raw = r.raw();
    let needle = b"fp-nocturne-keepout";
    assert!(!raw.windows(needle.len()).any(|w| w == needle));
}
