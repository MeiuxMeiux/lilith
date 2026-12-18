//! Voting: off by default; on = one vote per member per item, members only, no
//! anonymous votes, rate-limited, counted live.

use crate::common;

use std::sync::Arc;

use lilith_plugin_roadmap::{Error, Limiter};

fn public_id(b: &lilith_plugin_roadmap::Board) -> String {
    b.sync_cards(&common::nocturne()).unwrap();
    b.public_items().unwrap()[0].id.clone()
}

#[test]
fn voting_off_by_default() {
    let (b, _) = common::board("roadmap-votes-off");
    let id = public_id(&b);
    assert!(!b.voting().unwrap());
    assert!(matches!(b.vote(&id, "member-ada"), Err(Error::VotingOff)));
    assert!(!b.page().unwrap().contains("votes"));
    assert!(!b.api().unwrap().to_string().contains("votes"));
}

#[test]
fn duplicate_and_non_member_votes_refused() {
    let (b, _) = common::board("roadmap-votes-on");
    let id = public_id(&b);
    b.set_voting(true).unwrap();
    b.vote(&id, "member-ada").unwrap();
    assert!(matches!(b.vote(&id, "member-ada"), Err(Error::Duplicate)));
    assert!(matches!(b.vote(&id, "stranger"), Err(Error::NotMember)));
    assert!(
        matches!(b.vote(&id, ""), Err(Error::NotMember)),
        "no anonymous votes"
    );
    assert!(matches!(
        b.vote("missing", "member-bo"),
        Err(Error::NoItem(_))
    ));
    b.vote(&id, "member-bo").unwrap();
    assert_eq!(b.counts().unwrap()[&id], 2);
    assert!(b
        .page()
        .unwrap()
        .contains("Nocturne offline sync (2 votes)"));
    assert!(b.api().unwrap().to_string().contains("\"votes\":2"));
    b.set_voting(false).unwrap();
    assert!(matches!(b.vote(&id, "member-bo"), Err(Error::VotingOff)));
    b.set_voting(true).unwrap();
    assert_eq!(
        b.counts().unwrap()[&id],
        2,
        "turning voting off keeps votes"
    );
}

#[test]
fn votes_are_rate_limited_per_member() {
    let (b, clock) = common::board("roadmap-votes-rate");
    let c = clock.clone();
    let b = b.with_limiter(Limiter::new(1, 60_000, Arc::new(move || c.now())));
    let id = public_id(&b);
    b.set_voting(true).unwrap();
    b.vote(&id, "member-ada").unwrap();
    assert!(matches!(b.vote(&id, "member-ada"), Err(Error::RateLimited)));
    b.vote(&id, "member-bo").unwrap();
    clock.advance(60_000);
    assert!(matches!(b.vote(&id, "member-ada"), Err(Error::Duplicate)));
}

#[test]
fn own_votes_listed() {
    let (b, _) = common::board("roadmap-votes-own");
    let id = public_id(&b);
    b.set_voting(true).unwrap();
    assert!(b.voted("member-ada").unwrap().is_empty());
    b.vote(&id, "member-ada").unwrap();
    assert!(b.voted("member-ada").unwrap().contains(&id));
    assert!(b.voted("member-bo").unwrap().is_empty());
}
