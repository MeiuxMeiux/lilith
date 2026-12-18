//! W4-04 rank properties (pure, seeded sweeps): wilson lower bound within [0, 1] and
//! monotone in upvotes, hot decays with age, controversial peaks at balanced votes;
//! the existing new/top/hot sorts keep their order (votes_count.rs) and old/best/
//! controversial order a small fixture as expected.
mod common;

use common::votes::{dee, vrig, CY, DEE};
use common::{ADA, BO};
use lilith_plugin_community::votes::{controversial, hot, hot_rank, wilson_lower};
use lilith_plugin_community::{Rank, Target};

#[test]
fn wilson_is_bounded_and_monotone_in_upvotes() {
    for down in 0..60 {
        let mut last = -1.0;
        for up in 0..60 {
            let w = wilson_lower(up, down);
            assert!((0.0..=1.0).contains(&w), "w({up},{down}) = {w}");
            assert!(w >= last, "monotone: w({up},{down}) = {w} < {last}");
            last = w;
        }
    }
    assert_eq!(wilson_lower(0, 0), 0.0);
    assert!(
        wilson_lower(100, 1) > wilson_lower(5, 0),
        "more evidence wins"
    );
}

#[test]
fn hot_decays_with_age() {
    let h = 3_600_000;
    for score in [1_i64, 5, 120] {
        let ages: Vec<f64> = (0..48).map(|a| hot_rank(score, 0, a * h)).collect();
        assert!(ages.windows(2).all(|w| w[1] < w[0]), "score {score}");
        assert_eq!(hot(score, 0, 7 * h), hot_rank(score, 0, 7 * h));
    }
    assert_eq!(hot_rank(0, 0, h), 0.0);
}

#[test]
fn controversial_peaks_at_balanced_votes() {
    for total in 2..80_i64 {
        let peak = controversial(total / 2, total - total / 2);
        for up in 0..=total {
            assert!(
                controversial(up, total - up) <= peak,
                "total {total} up {up}"
            );
        }
    }
    assert_eq!(controversial(9, 0), 0.0, "one-sided is not controversial");
    assert!(
        controversial(50, 50) > controversial(5, 5),
        "more votes, more heat"
    );
}

#[test]
fn sorts_parse_and_order_a_fixture() {
    let names = ["best", "top", "new", "old", "hot", "controversial"];
    assert!(names.iter().all(|n| Rank::parse(n).is_some()));
    assert_eq!(Rank::parse("random"), None);
    let r = vrig("rank-fixture");
    let a = dee(&r.c, "docs", "two up, one down");
    r.clock.advance(1000);
    let b = dee(&r.c, "docs", "one up");
    r.clock.advance(1000);
    let c = dee(&r.c, "docs", "untouched");
    let vote = |m: &str, id: &str, v: i8| r.v.vote(m, &Target::Comment(id.into()), v).unwrap();
    for (m, id, v) in [(ADA, &a, 1), (BO, &a, 1), (CY, &a, -1), (ADA, &b, 1)] {
        vote(m, id, v);
    }
    let order = |m| r.v.rank_comments("docs", m).unwrap();
    assert_eq!(order(Rank::Old), [a.clone(), b.clone(), c.clone()]);
    assert_eq!(order(Rank::New), [c.clone(), b.clone(), a.clone()]);
    assert_eq!(
        order(Rank::Top),
        [b.clone(), a.clone(), c.clone()],
        "tie on 1: newer first"
    );
    assert_eq!(order(Rank::Controversial)[0], a, "the only split vote");
    assert_eq!(order(Rank::Best), [a, b, c]);
    assert!(r
        .c
        .post(&common::new("docs", None, DEE, common::text("x")))
        .is_ok());
}
