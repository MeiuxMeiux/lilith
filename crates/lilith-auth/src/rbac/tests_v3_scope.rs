//! RBAC v3 grant ops: assigning and scoping are separate permissions; no escalation;
//! grants and scopes are never deleted; v3 schema guards.

use super::tests::setup;
use super::tests_v2::{count, users};
use super::tests_v3::{global, grant};
use super::*;

#[test]
fn scope_edit_needs_roles_scope_not_just_assign() {
    let (_d, s, h, o) = setup();
    let (admin, m) = users(&s, &h, o);
    let perms = [
        "roles.assign",
        "content.view",
        "comments.moderate",
        "users.view",
        "anansi.moderate", // W3-04b default grant to moderator
    ];
    let pr = in_tx(&s, |c| {
        create_role(c, &h, admin, "promoter", &perms)?;
        define_scope(c, &h, admin, "section", "a")?;
        create_user(c, &h, o, "Nocturne Promoter", "promoter")
    })
    .unwrap();
    let g = grant(&s, &h, pr, m, "moderator", None, None).unwrap();
    assert!(global(&s, m, "comments.moderate").is_allow());
    let e = grant(&s, &h, pr, m, "moderator", Some(("section", "a")), None).unwrap_err();
    assert!(matches!(e, Error::Forbidden(p) if p == SCOPE));
    let e = in_tx(&s, |c| scope_grant(c, &h, pr, g, Some(("section", "a")))).unwrap_err();
    assert!(matches!(e, Error::Forbidden(p) if p == SCOPE));
    let e = in_tx(&s, |c| define_scope(c, &h, pr, "section", "b")).unwrap_err();
    assert!(matches!(e, Error::Forbidden(p) if p == SCOPE));
    in_tx(&s, |c| scope_grant(c, &h, admin, g, Some(("section", "a")))).unwrap();
    assert_eq!(
        global(&s, m, "comments.moderate"),
        Decision::Deny(Reason::OutOfScope)
    );
    let e = in_tx(&s, |c| {
        scope_grant(c, &h, admin, g, Some(("section", "zz")))
    })
    .unwrap_err();
    assert!(matches!(e, Error::Invalid(_)), "unregistered scope");
    let ev = h.events.lock().unwrap();
    assert!(ev
        .iter()
        .any(|e| matches!(e, Event::GrantScoped { grant, .. } if *grant == g)));
    assert!(ev.iter().any(|e| matches!(e, Event::ScopeDefined { .. })));
}

#[test]
fn assign_refuses_owner_escalation_and_bad_input() {
    let (_d, s, h, o) = setup();
    let (admin, m) = users(&s, &h, o);
    let ed = in_tx(&s, |c| {
        create_role(c, &h, o, "lead", &["roles.assign", "content.edit"])
    })
    .and_then(|_| in_tx(&s, |c| create_user(c, &h, o, "Nocturne Lead", "lead")))
    .unwrap();
    let e = grant(&s, &h, o, m, OWNER, None, None).unwrap_err();
    assert!(matches!(e, Error::OwnerOnly));
    let e = grant(&s, &h, ed, m, "admin", None, None).unwrap_err();
    assert!(matches!(e, Error::Forbidden(_)), "lead lacks admin's perms");
    let e = grant(&s, &h, m, admin, "member", None, None).unwrap_err();
    assert!(matches!(e, Error::Forbidden(p) if p == ASSIGN));
    let e = grant(&s, &h, o, m, "wizard", None, None).unwrap_err();
    assert!(matches!(e, Error::UnknownRole(_)));
    let e = grant(&s, &h, o, Ulid::new(), "editor", None, None).unwrap_err();
    assert!(matches!(e, Error::UnknownUser(_)));
    for (k, r) in [("Section", "a"), ("section", ""), ("a.b", "x")] {
        let e = in_tx(&s, |c| define_scope(c, &h, o, k, r)).unwrap_err();
        assert!(matches!(e, Error::Invalid(_)), "{k}/{r}");
    }
    assert_eq!(
        count(&s, "SELECT COUNT(*) FROM user_roles"),
        0,
        "nothing written"
    );
}

#[test]
fn grants_and_scopes_are_never_deleted() {
    let (_d, s, h, o) = setup();
    let (_a, m) = users(&s, &h, o);
    in_tx(&s, |c| define_scope(c, &h, o, "section", "a")).unwrap();
    grant(&s, &h, o, m, "editor", Some(("section", "a")), None).unwrap();
    for sql in [
        "DELETE FROM user_roles WHERE role = 'editor'",
        "UPDATE user_roles SET role = 'admin' WHERE role = 'editor'",
        "DELETE FROM rbac_scopes WHERE kind = 'section'",
        "UPDATE rbac_scopes SET ref = 'b' WHERE kind = 'section'",
        "INSERT INTO user_roles (id, user_id, role) VALUES ('x', 'y', 'owner')",
        "INSERT INTO user_roles (id, user_id, role, scope_kind) VALUES ('x', 'y', 'editor', 'k')",
    ] {
        assert!(
            s.write(|c| c.execute(sql, [])).is_err(),
            "{sql} should abort"
        );
    }
    let core =
        "SELECT COUNT(*) FROM rbac_default_grants WHERE perm IN ('roles.assign', 'roles.scope')";
    assert_eq!(count(&s, core), 2, "admin gets both by default");
}
