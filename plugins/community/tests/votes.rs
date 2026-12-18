//! N7-02: one vote per member (toggle / switch), modes and inheritance, reactions
//! allowlist, member / ban / shadow / rate-limit gates.
mod common;

use common::moderation::{modrig, MO};
use common::votes::{comment, votes_over, vrig, CY};
use common::{ADA, BO};
use lilith_plugin_community::comments::Limiter;
use lilith_plugin_community::{Error, Mode, Target, Votes};
use std::sync::Arc;

#[test]
fn double_vote_toggles_and_switch_moves_by_two() {
    let r = vrig("v-toggle");
    let t = comment(&r, "first");
    assert_eq!(r.v.vote(ADA, &t, 1).unwrap(), 1);
    assert_eq!(r.v.tally(&t).unwrap().score, 1);
    assert_eq!(r.v.vote(ADA, &t, 1).unwrap(), 0, "same value toggles off");
    assert_eq!(r.v.tally(&t).unwrap().score, 0);
    r.v.vote(ADA, &t, 1).unwrap();
    r.v.vote(BO, &t, 1).unwrap();
    assert_eq!(r.v.tally(&t).unwrap().score, 2);
    assert_eq!(r.v.vote(ADA, &t, -1).unwrap(), -1);
    let s = r.v.tally(&t).unwrap();
    assert_eq!(
        (s.up, s.down, s.score),
        (1, 1, 0),
        "switch up->down moves by 2"
    );
    let rows: Vec<(i64,)> = r
        .store
        .read(|c| c.all("SELECT COUNT(*) FROM community_votes", []))
        .unwrap();
    assert_eq!(rows[0].0, 2, "never a duplicate row");
    assert_eq!(r.v.recount().unwrap(), 0);
}

#[test]
fn modes_inherit_and_up_only_refuses_down() {
    let r = vrig("v-modes");
    let docs = Target::Node("docs".into());
    r.v.set_vote_mode("guides", Mode::Up).unwrap();
    assert_eq!(
        r.v.vote_mode("setup").unwrap(),
        Mode::Up,
        "nearest ancestor"
    );
    assert_eq!(r.v.vote_mode("blog").unwrap(), Mode::UpDown);
    let setup = Target::Node("setup".into());
    assert!(matches!(r.v.vote(ADA, &setup, -1), Err(Error::Bad(_))));
    assert_eq!(r.v.vote(ADA, &setup, 1).unwrap(), 1);
    r.v.set_vote_mode("docs", Mode::Off).unwrap();
    assert!(matches!(r.v.vote(ADA, &docs, 1), Err(Error::Off)));
    r.v.inherit_vote_mode("docs").unwrap();
    assert_eq!(r.v.vote(ADA, &docs, -1).unwrap(), -1);
    assert!(matches!(r.v.vote(ADA, &docs, 2), Err(Error::Bad(_))));
    let ghost = Target::Node("nowhere".into());
    assert!(matches!(r.v.vote(ADA, &ghost, 1), Err(Error::NoNode(_))));
    let none = Target::Comment("no-such".into());
    assert!(matches!(r.v.vote(ADA, &none, 1), Err(Error::NoComment(_))));
}

#[test]
fn reactions_allowlist_and_toggle() {
    let r = vrig("v-react");
    let t = comment(&r, "react to me");
    assert!(r.v.react(ADA, &t, "heart").unwrap());
    assert!(r.v.react(BO, &t, "heart").unwrap());
    assert!(r.v.react(ADA, &t, "eyes").unwrap());
    assert!(
        !r.v.react(BO, &t, "heart").unwrap(),
        "second press toggles off"
    );
    let s = r.v.tally(&t).unwrap();
    assert_eq!(s.reactions, vec![("eyes".into(), 1), ("heart".into(), 1)]);
    assert!(matches!(r.v.react(ADA, &t, "rocket"), Err(Error::Bad(_))));
    assert!(matches!(
        r.v.react(ADA, &t, "<b>hi</b>"),
        Err(Error::Bad(_))
    ));
    assert!(matches!(
        r.v.set_reactions("docs", &["lol"]),
        Err(Error::Bad(_))
    ));
    r.v.set_reactions("docs", &[]).unwrap();
    assert!(matches!(r.v.react(ADA, &t, "heart"), Err(Error::Off)));
    assert_eq!(r.v.reactions_allowed("blog").unwrap(), ["eyes", "heart"]);
    assert_eq!(r.v.recount().unwrap(), 0);
}

#[test]
fn non_member_and_rate_limit_refused() {
    let r = vrig("v-gates");
    let t = comment(&r, "gate");
    assert!(matches!(r.v.vote("stranger", &t, 1), Err(Error::NotMember)));
    assert!(matches!(r.v.vote("", &t, 1), Err(Error::NotMember)));
    assert!(matches!(
        r.v.react("stranger", &t, "heart"),
        Err(Error::NotMember)
    ));
    let clk = r.clock.clone();
    let tight =
        Votes::new(r.c.clone()).with_limiter(Limiter::new(2, 60_000, Arc::new(move || clk.now())));
    tight.vote(CY, &t, 1).unwrap();
    tight.vote(CY, &t, 1).unwrap();
    assert!(matches!(tight.vote(CY, &t, 1), Err(Error::RateLimited)));
    r.clock.advance(60_000);
    assert_eq!(tight.vote(CY, &t, 1).unwrap(), 1);
}

#[test]
fn banned_refused_shadowed_not_counted() {
    let m = modrig("v-sanction");
    let v = votes_over(&m.c, &m.clock);
    let t = Target::Node("docs".into());
    m.c.ban(MO, ADA, "spam", None).unwrap();
    assert!(matches!(v.vote(ADA, &t, 1), Err(Error::Banned)));
    assert!(matches!(v.react(ADA, &t, "heart"), Err(Error::Banned)));
    m.c.shadow_limit(MO, BO, "brigading", None).unwrap();
    assert_eq!(
        v.vote(BO, &t, 1).unwrap(),
        1,
        "the shadowed member sees success"
    );
    assert!(v.react(BO, &t, "heart").unwrap());
    assert_eq!(v.vote_of(BO, &t).unwrap(), 1);
    assert_eq!(
        v.tally(&t).unwrap(),
        Default::default(),
        "not counted publicly"
    );
    m.c.unshadow(MO, BO, "ok").unwrap();
    assert_eq!(v.vote(BO, &t, -1).unwrap(), -1);
    assert_eq!(v.tally(&t).unwrap().score, -1);
    assert_eq!(v.recount().unwrap(), 0);
}
