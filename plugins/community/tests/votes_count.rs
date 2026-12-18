//! N7-02: drift repair is logged, hot/top/new are golden orders under a frozen clock,
//! hidden comments refuse votes.
mod common;

use common::moderation::{modrig, MO};
use common::votes::{comment, dee, votes_over, vrig, CY};
use common::{say, ADA, BO};
use lilith_plugin_community::{Error, Rank, Target};

#[test]
fn recount_repairs_drift_and_logs_it() {
    let r = vrig("v-drift");
    let t = comment(&r, "drift");
    r.v.vote(ADA, &t, 1).unwrap();
    r.v.vote(BO, &t, 1).unwrap();
    r.v.react(CY, &t, "heart").unwrap();
    r.store
        .write(|c| {
            c.execute(
                "UPDATE community_counters SET n = n + 5 WHERE key = 'up'",
                [],
            )?;
            c.execute(
                "UPDATE community_counters SET n = 0 WHERE key = 'r:heart'",
                [],
            )
        })
        .unwrap();
    assert_eq!(r.v.tally(&t).unwrap().up, 7);
    assert_eq!(r.v.recount().unwrap(), 2);
    let s = r.v.tally(&t).unwrap();
    assert_eq!((s.up, s.reactions.clone()), (2, vec![("heart".into(), 1)]));
    let log: Vec<(String, i64, i64)> = r
        .store
        .read(|c| {
            c.all(
                "SELECT key, was, fixed FROM community_counter_repairs ORDER BY key",
                [],
            )
        })
        .unwrap();
    assert_eq!(log, [("r:heart".into(), 0, 1), ("up".into(), 7, 2)]);
    assert_eq!(r.v.recount().unwrap(), 0, "second pass finds nothing");
}

#[test]
fn hot_top_new_golden_order_with_frozen_clock() {
    let r = vrig("v-hot");
    let hour = 3_600_000;
    let a = dee(&r.c, "docs", "old but popular");
    r.clock.advance(10 * hour);
    let b = dee(&r.c, "docs", "recent, two votes");
    r.clock.advance(hour);
    let c = dee(&r.c, "docs", "fresh, no votes");
    r.clock.advance(1);
    let d = dee(&r.c, "docs", "fresh, one vote");
    let e = dee(&r.c, "docs", "fresh, downvoted");
    for m in [ADA, BO, CY] {
        r.v.vote(m, &Target::Comment(a.clone()), 1).unwrap();
    }
    for m in [ADA, BO] {
        r.v.vote(m, &Target::Comment(b.clone()), 1).unwrap();
    }
    r.v.vote(CY, &Target::Comment(d.clone()), 1).unwrap();
    r.v.vote(CY, &Target::Comment(e.clone()), -1).unwrap();
    let hot = r.v.rank_comments("docs", Rank::Hot).unwrap();
    assert_eq!(
        hot,
        [b.as_str(), d.as_str(), a.as_str(), c.as_str(), e.as_str()]
    );
    assert_eq!(r.v.rank_comments("docs", Rank::Hot).unwrap(), hot, "stable");
    assert_eq!(
        r.v.rank_comments("docs", Rank::Top).unwrap(),
        [a.as_str(), b.as_str(), d.as_str(), c.as_str(), e.as_str()]
    );
    let new = r.v.rank_comments("docs", Rank::New).unwrap();
    assert_eq!(new[2..], [c.as_str(), b.as_str(), a.as_str()]);
    r.clock.advance(1000 * hour);
    let later = r.v.rank_comments("docs", Rank::Hot).unwrap();
    assert_eq!(
        later,
        [a.as_str(), b.as_str(), d.as_str(), c.as_str(), e.as_str()],
        "decay: all old, score order"
    );
}

#[test]
fn hidden_comment_refuses_votes() {
    let m = modrig("v-hidden");
    let v = votes_over(&m.c, &m.clock);
    let id = say(&m.c, "docs", None, "to hide");
    m.c.hide(MO, &id, "off topic").unwrap();
    let t = Target::Comment(id);
    assert!(matches!(v.vote(BO, &t, 1), Err(Error::NoComment(_))));
    assert!(matches!(v.react(BO, &t, "heart"), Err(Error::NoComment(_))));
}
