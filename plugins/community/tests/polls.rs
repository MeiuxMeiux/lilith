//! N7-03 member polls: close-time boundary, pick validation (multi-choice max picks),
//! one ballot per member with change per config, banned refused, counts + recount.
mod common;

use common::moderation::{modrig, MO};
use common::polls::{polls_over, prig, spec, HOUR};
use common::{ADA, BO};
use lilith_plugin_community::polls::{PollError, Viewer};
use lilith_plugin_community::Error;

#[test]
fn closed_poll_rejects_votes_at_the_boundary() {
    let r = prig("poll_close");
    let id = r.p.create(MO, &spec(&r.clock)).unwrap();
    r.clock.advance(HOUR - 1);
    assert_eq!(
        r.p.vote(ADA, &id, &[0]).unwrap(),
        vec![0],
        "one ms before close"
    );
    r.clock.advance(1);
    assert!(
        matches!(r.p.vote(BO, &id, &[1]), Err(PollError::Closed)),
        "at close"
    );
    r.clock.advance(HOUR);
    assert!(
        matches!(r.p.vote(BO, &id, &[1]), Err(PollError::Closed)),
        "after close"
    );
    let res =
        r.p.results_for(&r.p.get(&id).unwrap(), Viewer::Anonymous)
            .unwrap();
    assert_eq!(res.unwrap().counts, vec![1, 0, 0]);
}

#[test]
fn multi_choice_over_max_picks_refused() {
    let r = prig("poll_multi");
    let mut s = spec(&r.clock);
    s.max_picks = 2;
    let id = r.p.create(MO, &s).unwrap();
    let bad = |e| matches!(e, Err(PollError::Community(Error::Bad(_))));
    assert!(
        bad(r.p.vote(ADA, &id, &[0, 1, 2])),
        "three picks of max two"
    );
    assert!(bad(r.p.vote(ADA, &id, &[0, 0])), "duplicate pick");
    assert!(bad(r.p.vote(ADA, &id, &[3])), "no such option");
    assert!(bad(r.p.vote(ADA, &id, &[])), "empty ballot");
    assert_eq!(r.p.vote(ADA, &id, &[2, 0]).unwrap(), vec![0, 2]);
    let p = r.p.get(&id).unwrap();
    let res = r.p.results_for(&p, Viewer::Anonymous).unwrap().unwrap();
    assert_eq!((res.counts, res.ballots), (vec![1, 0, 1], 1));
}

#[test]
fn duplicate_ballot_refused_unless_changes_allowed() {
    let r = prig("poll_dup");
    let fixed = r.p.create(MO, &spec(&r.clock)).unwrap();
    r.p.vote(ADA, &fixed, &[0]).unwrap();
    let again = r.p.vote(ADA, &fixed, &[1]);
    assert!(matches!(again, Err(PollError::Community(Error::Duplicate))));
    assert_eq!(
        r.p.ballot_of(&fixed, Viewer::Member(ADA)).unwrap(),
        Some(vec![0])
    );

    let mut s = spec(&r.clock);
    s.allow_change = true;
    let open = r.p.create(MO, &s).unwrap();
    r.p.vote(ADA, &open, &[0]).unwrap();
    r.p.vote(ADA, &open, &[2]).unwrap();
    let res =
        r.p.results_for(&r.p.get(&open).unwrap(), Viewer::Anonymous)
            .unwrap()
            .unwrap();
    assert_eq!(
        (res.counts, res.ballots),
        (vec![0, 0, 1], 1),
        "moved, not added"
    );
    r.clock.advance(HOUR);
    assert!(matches!(r.p.vote(ADA, &open, &[1]), Err(PollError::Closed)));
}

#[test]
fn non_members_and_banned_members_refused_guests_on_member_polls_too() {
    let m = modrig("poll_ban");
    let (p, pow) = polls_over(&m.c, &m.clock);
    let id = p.create(MO, &spec(&m.clock)).unwrap();
    let nm = p.vote("member-stranger", &id, &[0]);
    assert!(matches!(nm, Err(PollError::Community(Error::NotMember))));
    m.c.ban(MO, ADA, "spam", None).unwrap();
    let b = p.vote(ADA, &id, &[0]);
    assert!(matches!(b, Err(PollError::Community(Error::Banned))));
    let g = common::polls::solved(&pow, &lilith_plugin_community::Polls::guest_id(), "c1");
    let gv = p.vote_guest(&g, &id, &[0]);
    assert!(matches!(gv, Err(PollError::Community(Error::NotMember))));
    assert_eq!(p.ballot_of(&id, Viewer::Member(ADA)).unwrap(), None);
}

#[test]
fn create_validates_and_recount_repairs_drift() {
    let r = prig("poll_recount");
    let mut s = spec(&r.clock);
    s.options.truncate(1);
    assert!(r.p.create(MO, &s).is_err(), "one option");
    let mut s = spec(&r.clock);
    s.closes_at = None;
    s.visibility = lilith_plugin_community::polls::Visibility::AfterClose;
    assert!(
        r.p.create(MO, &s).is_err(),
        "after-close without a close time"
    );
    let mut s = spec(&r.clock);
    s.node = "nowhere".into();
    assert!(r.p.create(MO, &s).is_err(), "unknown node");

    let id = r.p.create(MO, &spec(&r.clock)).unwrap();
    r.p.vote(ADA, &id, &[1]).unwrap();
    r.p.vote(BO, &id, &[1]).unwrap();
    assert_eq!(r.p.recount().unwrap(), 0, "cache exact");
    common::polls::corrupt(&r, &id);
    assert_eq!(r.p.recount().unwrap(), 1);
    let res =
        r.p.results_for(&r.p.get(&id).unwrap(), Viewer::Anonymous)
            .unwrap()
            .unwrap();
    assert_eq!((res.counts, res.ballots), (vec![0, 2, 0], 2));
}
