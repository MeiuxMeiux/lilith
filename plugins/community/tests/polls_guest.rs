//! N7-03 guest ballots and per-viewer results: PoW gate (real kernel K1-09 `Pow`),
//! honeypot, rate limit per client key, results hidden until vote / close.
mod common;

use common::moderation::MO;
use common::polls::{prig, solved, spec, HOUR};
use common::{ADA, BO};
use lilith_plugin_community::polls::{PollError, Viewer, Visibility, Voters};
use lilith_plugin_community::{Error, Polls};

fn guest_poll(r: &common::polls::PollRig) -> String {
    let mut s = spec(&r.clock);
    s.voters = Voters::Guest;
    r.p.create(MO, &s).unwrap()
}

fn is(e: Result<Vec<u16>, PollError>, want: fn(&Error) -> bool) -> bool {
    matches!(e, Err(PollError::Community(ref x)) if want(x))
}

#[test]
fn guest_without_valid_pow_refused() {
    let r = prig("poll_pow");
    let id = guest_poll(&r);
    let g = Polls::guest_id();
    let mut b = solved(&r.pow, &g, "c1");
    b.solution = "x".into();
    assert!(
        is(r.p.vote_guest(&b, &id, &[0]), |e| matches!(e, Error::Bot)),
        "wrong"
    );
    b.challenge = "forged.1.8.00".into();
    b.solution = "1".into();
    assert!(
        is(r.p.vote_guest(&b, &id, &[0]), |e| matches!(e, Error::Bot)),
        "forged"
    );
    let ok = solved(&r.pow, &g, "c1");
    assert_eq!(r.p.vote_guest(&ok, &id, &[1]).unwrap(), vec![1]);
    let g2 = Polls::guest_id();
    let replay = common::polls::PollRig::replay(&ok, &g2);
    assert!(
        is(r.p.vote_guest(&replay, &id, &[0]), |e| matches!(
            e,
            Error::Bot
        )),
        "spent"
    );
    assert_eq!(
        r.p.ballot_of(&id, Viewer::Guest(&g)).unwrap(),
        Some(vec![1])
    );
    assert_eq!(r.p.ballot_of(&id, Viewer::Guest(&g2)).unwrap(), None);
}

#[test]
fn guest_honeypot_bad_id_and_rate_limit_refused() {
    let r = prig("poll_guest_rl");
    let id = guest_poll(&r);
    let mut hp = solved(&r.pow, &Polls::guest_id(), "c1");
    hp.honeypot = "http://spam".into();
    assert!(is(r.p.vote_guest(&hp, &id, &[0]), |e| matches!(
        e,
        Error::Bot
    )));
    let bad = solved(&r.pow, "not-a-guest", "c1");
    assert!(is(r.p.vote_guest(&bad, &id, &[0]), |e| matches!(
        e,
        Error::Bad(_)
    )));
    // Limit 3 a minute per client key: three pass, the fourth is refused.
    for _ in 0..3 {
        r.p.vote_guest(&solved(&r.pow, &Polls::guest_id(), "c9"), &id, &[0])
            .unwrap();
    }
    let over = solved(&r.pow, &Polls::guest_id(), "c9");
    assert!(is(r.p.vote_guest(&over, &id, &[0]), |e| matches!(
        e,
        Error::RateLimited
    )));
    let other = solved(&r.pow, &Polls::guest_id(), "c2");
    assert!(
        r.p.vote_guest(&other, &id, &[0]).is_ok(),
        "another client unaffected"
    );
    r.clock.advance(60_000);
    assert!(
        r.p.vote_guest(&over_again(&r), &id, &[0]).is_ok(),
        "window reset"
    );
}

fn over_again(r: &common::polls::PollRig) -> lilith_plugin_community::polls::GuestBallot {
    solved(&r.pow, &Polls::guest_id(), "c9")
}

#[test]
fn results_hidden_per_viewer_until_vote_or_close() {
    let r = prig("poll_vis");
    let mut s = spec(&r.clock);
    s.visibility = Visibility::AfterVote;
    let after_vote = r.p.create(MO, &s).unwrap();
    let p = r.p.get(&after_vote).unwrap();
    r.p.vote(ADA, &after_vote, &[2]).unwrap();
    let seen = r.p.results_for(&p, Viewer::Member(ADA)).unwrap();
    assert_eq!(seen.unwrap().counts, vec![0, 0, 1], "voter sees results");
    assert!(
        r.p.results_for(&p, Viewer::Member(BO)).unwrap().is_none(),
        "non-voter"
    );
    assert!(r.p.results_for(&p, Viewer::Anonymous).unwrap().is_none());
    let html = r.p.html_for(&after_vote, Viewer::Member(BO)).unwrap();
    assert!(html.contains("hidden") && !html.contains("vote"), "{html}");

    s.visibility = Visibility::AfterClose;
    let after_close = r.p.create(MO, &s).unwrap();
    let q = r.p.get(&after_close).unwrap();
    r.p.vote(ADA, &after_close, &[0]).unwrap();
    assert!(
        r.p.results_for(&q, Viewer::Member(ADA)).unwrap().is_none(),
        "even voter"
    );
    r.clock.advance(HOUR);
    assert!(
        r.p.results_for(&q, Viewer::Anonymous).unwrap().is_some(),
        "after close"
    );
    assert!(
        r.p.results_for(&p, Viewer::Member(BO)).unwrap().is_some(),
        "closed: all"
    );
}
