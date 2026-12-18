//! Moderator actions: live RBAC (403 otherwise), one audit row each with a verifying
//! chain, flags (one per member per item) into the queue, ban expiry at the boundary.

mod common;

use axum::http::StatusCode;
use common::moderation::{modrig, MO};
use common::{new, say, text, ADA, BO};
use lilith_kernel::audit;
use lilith_plugin_community::Error;

fn forbidden<T: std::fmt::Debug>(r: Result<T, Error>) {
    let e = r.unwrap_err();
    assert!(matches!(e, Error::Forbidden), "{e:?}");
    assert_eq!(e.status(), StatusCode::FORBIDDEN);
}

#[test]
fn non_moderator_actions_are_403_and_unaudited() {
    let r = modrig("mod_forbid");
    r.c.set_comments("docs", true).unwrap();
    let id = say(&r.c, "docs", None, "Nocturne");
    forbidden(r.c.approve(BO, &id, "x"));
    forbidden(r.c.hide(BO, &id, "x"));
    forbidden(r.c.ban(BO, ADA, "x", None));
    forbidden(r.c.unban(BO, ADA, "x"));
    forbidden(r.c.shadow_limit(BO, ADA, "x", None));
    forbidden(r.c.unshadow(BO, ADA, "x"));
    forbidden(r.c.queue(BO));
    forbidden(r.c.ban(MO, MO, "self", None));
    r.mods.lock().unwrap().push(ADA.into());
    forbidden(r.c.ban(MO, ADA, "a moderator", None));
    r.mods.lock().unwrap().clear();
    forbidden(r.c.hide(MO, &id, "role revoked, checked live"));
    assert_eq!(r.audit_rows(), 0);
}

#[test]
fn every_action_is_one_audit_row_and_the_chain_verifies() {
    let r = modrig("mod_audit");
    r.c.set_comments("docs", true).unwrap();
    let id = say(&r.c, "docs", None, "Nocturne");
    let until = Some(r.clock.now() + 60_000);
    r.c.hide(MO, &id, "off topic").unwrap();
    r.c.approve(MO, &id, "on reflection fine").unwrap();
    r.c.ban(MO, BO, "spam", until).unwrap();
    r.c.unban(MO, BO, "appeal").unwrap();
    r.c.shadow_limit(MO, BO, "flood", until).unwrap();
    r.c.unshadow(MO, BO, "ok").unwrap();
    assert_eq!(r.audit_rows(), 6);
    assert!(r.audit_ok());
    let (actor, action, target, data): (String, String, String, String) = r
        .audit
        .read(|c| {
            c.one(
                "SELECT actor, action, target, data FROM audit_log WHERE seq = 3",
                [],
            )
        })
        .unwrap();
    assert_eq!((actor.as_str(), action.as_str()), (MO, "community.ban"));
    assert_eq!(target, format!("member:{BO}"));
    assert!(data.contains("\"reason\":\"spam\""), "{data}");
    let past = Some(r.clock.now());
    assert!(matches!(r.c.ban(MO, BO, "x", past), Err(Error::Bad(_))));
    assert!(matches!(r.c.hide(MO, &id, "  "), Err(Error::Bad(_))));
    assert!(matches!(
        r.c.hide(MO, "ghost", "x"),
        Err(Error::NoComment(_))
    ));
    assert_eq!(r.audit_rows(), 6);
    assert!(matches!(
        audit::verify(&r.audit).unwrap(),
        audit::Verdict::Intact { rows: 6, .. }
    ));
}

#[test]
fn flags_are_one_per_member_and_feed_the_queue() {
    let r = modrig("mod_flags");
    r.c.set_comments("docs", true).unwrap();
    let id = say(&r.c, "docs", None, "Nocturne");
    r.c.flag(BO, &id, "spam", "looks like an ad").unwrap();
    let dup = r.c.flag(BO, &id, "abuse", "").unwrap_err();
    assert!(matches!(dup, Error::Duplicate));
    assert_eq!(dup.status(), StatusCode::CONFLICT);
    assert!(matches!(
        r.c.flag(ADA, &id, "spam", ""),
        Err(Error::Bad("own comment"))
    ));
    assert!(matches!(r.c.flag(MO, &id, "nope", ""), Err(Error::Bad(_))));
    assert!(matches!(
        r.c.flag("member-gone", &id, "spam", ""),
        Err(Error::NotMember)
    ));
    r.c.flag(MO, &id, "other", "").unwrap();
    let q = r.c.queue(MO).unwrap();
    assert_eq!(q.len(), 1);
    assert_eq!((q[0].open_flags, q[0].held), (2, false));
    assert_eq!(q[0].reasons, vec!["other".to_string(), "spam".into()]);
    r.c.approve(MO, &id, "not spam").unwrap();
    assert!(r.c.queue(MO).unwrap().is_empty());
    let again = r.c.flag(BO, &id, "spam", "");
    assert!(
        matches!(again, Err(Error::Duplicate)),
        "resolved flags still count"
    );
}

#[test]
fn ban_expiry_lifts_at_the_boundary() {
    let r = modrig("mod_ban");
    r.c.set_comments("docs", true).unwrap();
    let expires = r.clock.now() + 3_600_000;
    r.c.ban(MO, BO, "cool off", Some(expires)).unwrap();
    let post = || r.c.post(&new("docs", None, BO, text("hi")));
    let e = post().unwrap_err();
    assert!(matches!(e, Error::Banned) && e.status() == StatusCode::FORBIDDEN);
    r.clock.advance(expires - 1 - r.clock.now());
    assert!(
        matches!(post(), Err(Error::Banned)),
        "still banned 1 ms before"
    );
    r.clock.advance(1);
    post().expect("lifted exactly at expires_at");

    r.c.ban(MO, BO, "again", None).unwrap();
    r.clock.advance(365 * 86_400_000);
    assert!(
        matches!(post(), Err(Error::Banned)),
        "no expiry = until unbanned"
    );
    r.c.unban(MO, BO, "lifted").unwrap();
    post().unwrap();
    assert_eq!(r.audit_rows(), 3);
}
