//! N7-08 moderation cases: shadow-limited and banned authors notify nobody, held
//! content notifies only after approval (once), hidden/deleted comments stay silent.
mod common;

use common::moderation::{MO, NEWBIE};
use common::notify::nrig;
use common::{new, text, ADA, BO};
use lilith_plugin_community::Error;

const DAY: i64 = 86_400_000;

#[test]
fn shadow_limited_author_notifies_nobody() {
    let r = nrig("n-shadow", None);
    let top = r.n.post(&new("docs", None, ADA, text("hello"))).unwrap();
    r.m.c.shadow_limit(MO, BO, "spam", None).unwrap();
    r.n.post(&new("docs", Some(&top), BO, text("buy @ada")))
        .unwrap();
    assert_eq!(r.n.unread_count(ADA).unwrap(), 0);
}

#[test]
fn banned_author_notifies_nobody_even_on_approval() {
    let r = nrig("n-ban", None);
    let top = r.n.post(&new("docs", None, ADA, text("hello"))).unwrap();
    r.m.c.ban(MO, BO, "abuse", None).unwrap();
    assert!(matches!(
        r.n.post(&new("docs", Some(&top), BO, text("@ada"))),
        Err(Error::Banned)
    ));
    // A held post whose author is banned before approval stays silent.
    let held =
        r.n.post(&new("docs", Some(&top), NEWBIE, text("hi @ada")))
            .unwrap();
    r.m.c
        .ban(MO, NEWBIE, "abuse", Some(r.m.clock.now() + DAY))
        .unwrap();
    r.n.approve(MO, &held, "ok").unwrap();
    assert_eq!(r.n.unread_count(ADA).unwrap(), 0);
}

#[test]
fn held_notifies_only_after_approval_once() {
    let r = nrig("n-held", None);
    let top = r.n.post(&new("docs", None, ADA, text("hello"))).unwrap();
    let held =
        r.n.post(&new("docs", Some(&top), NEWBIE, text("hi @bo")))
            .unwrap();
    assert_eq!(r.n.unread_count(ADA).unwrap(), 0, "held: nothing yet");
    assert_eq!(r.n.unread_count(BO).unwrap(), 0);
    assert!(
        matches!(r.n.approve(ADA, &held, "ok"), Err(Error::Forbidden)),
        "live RBAC"
    );
    r.n.approve(MO, &held, "looks fine").unwrap();
    assert_eq!(r.n.unread_count(ADA).unwrap(), 1);
    assert_eq!(r.n.unread_count(BO).unwrap(), 1);
    r.n.approve(MO, &held, "again").unwrap();
    assert_eq!(r.n.unread_count(ADA).unwrap(), 1, "re-approval: no dupe");
    assert!(r.m.audit_ok());
}

#[test]
fn hidden_or_deleted_comment_notifies_nobody() {
    let r = nrig("n-hidden", None);
    let top =
        r.m.c
            .post(&new("docs", None, ADA, text("hey @bo")))
            .unwrap();
    r.m.c.hide(MO, &top, "off topic").unwrap();
    assert_eq!(r.n.deliver(&top).unwrap(), 0);
    let gone =
        r.m.c
            .post(&new("docs", None, ADA, text("hey @bo")))
            .unwrap();
    r.m.c.delete(&gone, ADA).unwrap();
    assert_eq!(r.n.deliver(&gone).unwrap(), 0);
    assert_eq!(r.n.unread_count(BO).unwrap(), 0);
}
