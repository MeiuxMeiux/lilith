//! RBAC v3 decisions: can_on reasons, expiry, subtree scope, inert plugin perms.

use lilith_store::{Store, Ulid};

use super::tests::{setup, Rec};
use super::tests_v2::{mail, reg, users};
use super::*;

pub(super) fn on(s: &Store, u: Ulid, p: &str, r: &Resource) -> Decision {
    s.read(|c| Ok(can_on(c, u, p, r))).unwrap().unwrap()
}

pub(super) fn global(s: &Store, u: Ulid, p: &str) -> Decision {
    on(s, u, p, &Resource::global())
}

pub(super) fn grant(
    s: &Store,
    h: &Rec,
    actor: Ulid,
    user: Ulid,
    role: &str,
    scope: Option<(&str, &str)>,
    exp: Option<i64>,
) -> Result<Ulid> {
    in_tx(s, |c| assign_role(c, h, actor, user, role, scope, exp))
}

const DENY: fn(Reason) -> Decision = Decision::Deny;

#[test]
fn unknown_permission_and_unknown_role_deny() {
    let (_d, s, h, o) = setup();
    let (_a, m) = users(&s, &h, o);
    assert_eq!(global(&s, m, "nocturne.zap"), DENY(Reason::Unregistered));
    assert_eq!(global(&s, m, "content.edit"), DENY(Reason::NoGrant));
    let raw = "INSERT INTO user_roles (id, user_id, role) VALUES (?1, ?2, 'wizard')";
    s.write(|c| c.execute(raw, lilith_store::params![Ulid::new(), m]))
        .unwrap();
    assert_eq!(global(&s, m, "content.edit"), DENY(Reason::UnknownRole));
    assert!(
        global(&s, m, "content.view").is_allow(),
        "primary role still counts"
    );
    assert_eq!(
        global(&s, Ulid::new(), "content.view"),
        DENY(Reason::NoGrant)
    );
    assert_eq!(
        global(&s, o, "anything.at_all"),
        DENY(Reason::Unregistered),
        "owner * covers registered perms only"
    );
    assert!(global(&s, o, "settings.passphrase").is_allow());
}

#[test]
fn expired_grant_denies_and_live_grant_allows() {
    let (_d, s, h, o) = setup();
    let (_a, m) = users(&s, &h, o);
    grant(&s, &h, o, m, "editor", None, Some(1)).unwrap();
    assert_eq!(global(&s, m, "content.edit"), DENY(Reason::Expired));
    assert!(!s.read(|c| Ok(can(c, m, "content.edit"))).unwrap().unwrap());
    let at0 = |c: &lilith_store::Conn<'_>| {
        Ok(super::decide::decide_at(
            c,
            m,
            "content.edit",
            &Resource::global(),
            0,
        ))
    };
    let soon = s.read(at0).unwrap().unwrap();
    assert!(soon.is_allow(), "before expiry it held");
    let g = grant(&s, &h, o, m, "editor", None, Some(i64::MAX)).unwrap();
    assert!(global(&s, m, "content.edit").is_allow());
    assert!(s.read(|c| Ok(can(c, m, "content.edit"))).unwrap().unwrap());
    let listed = s.read(|c| Ok(perms_of(c, m))).unwrap().unwrap();
    assert!(
        listed.contains(&"content.publish".to_string()),
        "{listed:?}"
    );
    in_tx(&s, |c| revoke_grant(c, &h, o, g)).unwrap();
    assert_eq!(global(&s, m, "content.edit"), DENY(Reason::Expired));
    let e = in_tx(&s, |c| revoke_grant(c, &h, o, g)).unwrap_err();
    assert!(matches!(e, Error::Invalid(_)), "already revoked");
}

#[test]
fn moderator_scoped_to_a_reaches_children_not_sibling() {
    let (_d, s, h, o) = setup();
    let (_a, m) = users(&s, &h, o);
    in_tx(&s, |c| {
        define_scope(c, &h, o, "section", "a")?;
        define_scope(c, &h, o, "section", "b")
    })
    .unwrap();
    grant(&s, &h, o, m, "moderator", Some(("section", "a")), None).unwrap();
    let p = "comments.moderate";
    let a = Resource::new("section", "a", &[]);
    let child = Resource::new("section", "a/7", &["a"]);
    let grandchild = Resource::new("section", "a/7/2", &["a", "a/7"]);
    let sibling = Resource::new("section", "b", &[]);
    let other_kind = Resource::new("store", "a", &[]);
    for r in [&a, &child, &grandchild] {
        assert!(on(&s, m, p, r).is_allow(), "{r:?}");
    }
    assert_eq!(on(&s, m, p, &sibling), DENY(Reason::OutOfScope));
    assert_eq!(on(&s, m, p, &other_kind), DENY(Reason::OutOfScope));
    assert_eq!(global(&s, m, p), DENY(Reason::OutOfScope));
    assert!(
        !s.read(|c| Ok(can(c, m, p))).unwrap().unwrap(),
        "can() is global"
    );
    assert!(!s
        .read(|c| Ok(perms_of(c, m)))
        .unwrap()
        .unwrap()
        .contains(&p.into()));
    let fake = Resource::new("section", "b/1", &["b"]);
    assert_eq!(on(&s, m, p, &fake), DENY(Reason::OutOfScope));
}

#[test]
fn inactive_plugin_perm_denies_even_owner() {
    let (_d, s, h, o) = setup();
    let (a, m) = users(&s, &h, o);
    reg(&s, "mail", &mail()).unwrap();
    grant(&s, &h, o, m, "admin", None, None).unwrap();
    assert!(
        global(&s, m, "mail.send").is_allow(),
        "via the extra admin grant"
    );
    in_tx(&s, |c| set_plugin_active(c, "mail", false)).unwrap();
    for u in [o, a, m] {
        assert_eq!(global(&s, u, "mail.send"), DENY(Reason::Inactive));
    }
}
