//! N7-08: reply + mention notifications (one each, no self-notify, no dupes on edit),
//! mark-read keeps the row, prefs off, live member checks (moderation: notify_mod.rs).
mod common;

use common::moderation::MO;
use common::notify::nrig;
use common::{new, text, ADA, BO};
use lilith_plugin_community::{Error, NotifyKind, Pref};

#[test]
fn reply_and_mention_make_one_each_and_never_self() {
    let r = nrig("n-basic", None);
    let top = r.n.post(&new("docs", None, ADA, text("hello"))).unwrap();
    let re =
        r.n.post(&new("docs", Some(&top), BO, text("hi @ada and @bo")))
            .unwrap();
    let ada = r.n.unread(ADA).unwrap();
    let kinds: Vec<_> = ada.iter().map(|n| n.kind).collect();
    assert_eq!(ada.len(), 2, "reply + mention: one each");
    assert!(kinds.contains(&NotifyKind::Reply) && kinds.contains(&NotifyKind::Mention));
    assert!(ada.iter().all(|n| n.comment_id == re && n.actor_id == BO));
    assert!(
        r.n.unread(BO).unwrap().is_empty(),
        "self-mention notifies nobody"
    );
    // Replying to yourself notifies nobody either.
    r.n.post(&new("docs", Some(&top), ADA, text("me again")))
        .unwrap();
    assert_eq!(r.n.unread_count(ADA).unwrap(), 2);
}

#[test]
fn edit_and_redelivery_never_duplicate_but_reach_new_mentions() {
    let r = nrig("n-edit", None);
    let top =
        r.n.post(&new("docs", None, ADA, text("hello @bo")))
            .unwrap();
    assert_eq!(r.n.unread_count(BO).unwrap(), 1);
    r.n.edit(&top, ADA, &text("hello again @bo")).unwrap();
    assert_eq!(r.n.deliver(&top).unwrap(), 0);
    assert_eq!(r.n.unread_count(BO).unwrap(), 1, "no dupe on edit");
    r.n.edit(&top, ADA, &text("hello @bo and @mo")).unwrap();
    assert_eq!(
        r.n.unread_count(MO).unwrap(),
        0,
        "mo has no handle: not a member mention"
    );
    let re = r.n.post(&new("docs", Some(&top), BO, text("ok"))).unwrap();
    r.n.edit(&re, BO, &text("ok @ada")).unwrap();
    let kinds: Vec<_> = r.n.unread(ADA).unwrap().iter().map(|n| n.kind).collect();
    assert_eq!(
        kinds.len(),
        2,
        "edit adds the new mention once, reply stays one"
    );
}

#[test]
fn mark_read_keeps_the_row_and_is_member_scoped() {
    let r = nrig("n-read", None);
    r.n.post(&new("docs", None, ADA, text("ping @bo"))).unwrap();
    let id = r.n.unread(BO).unwrap()[0].id.clone();
    assert!(
        matches!(r.n.mark_read(ADA, &id), Err(Error::Forbidden)),
        "not yours"
    );
    assert!(matches!(r.n.mark_read(BO, "nope"), Err(Error::Forbidden)));
    r.m.clock.advance(5);
    r.n.mark_read(BO, &id).unwrap();
    let at = r.n.inbox(BO).unwrap()[0].read_at.unwrap();
    r.m.clock.advance(5);
    r.n.mark_read(BO, &id).unwrap();
    let all = r.n.inbox(BO).unwrap();
    assert_eq!(all.len(), 1, "row kept after mark-read");
    assert_eq!(all[0].read_at, Some(at), "first read wins");
    assert!(r.n.unread(BO).unwrap().is_empty());
    assert!(matches!(r.n.unread("member-ghost"), Err(Error::NotMember)));
    assert!(matches!(r.n.mark_all_read(""), Err(Error::NotMember)));
}

#[test]
fn pref_off_creates_nothing_and_site_resumes() {
    let r = nrig("n-off", None);
    r.n.set_pref(BO, Pref::Off).unwrap();
    r.n.post(&new("docs", None, ADA, text("hey @bo"))).unwrap();
    assert_eq!(r.n.unread_count(BO).unwrap(), 0);
    r.n.set_pref(BO, Pref::Site).unwrap();
    r.n.post(&new("docs", None, ADA, text("hey again @bo")))
        .unwrap();
    assert_eq!(r.n.unread_count(BO).unwrap(), 1);
}
