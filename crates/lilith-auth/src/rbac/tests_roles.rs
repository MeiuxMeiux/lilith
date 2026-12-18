//! Built-in role freeze, custom roles and escalation tests.

use super::tests::setup;
use super::*;

#[test]
fn builtins_are_seeded_and_migration_is_idempotent() {
    let (d, s, _h, _o) = setup();
    let n = s.read(|c| c.one::<(i64,)>("SELECT COUNT(*) FROM roles WHERE builtin = 1", []));
    assert_eq!(n.unwrap().0, BUILTIN.len() as i64);
    let again =
        lilith_store::migrate::run(&d.path().join("nocturne.sqlite"), &migrations().unwrap());
    assert!(again.unwrap().applied.is_empty());
}

#[test]
fn builtins_cannot_be_edited_or_deleted() {
    let (_d, s, h, owner) = setup();
    for role in ["admin", "owner", "member"] {
        let e = in_tx(&s, |c| grant_perm(c, &h, owner, role, "content.edit")).unwrap_err();
        assert!(matches!(e, Error::BuiltinRole(_)), "grant {role}");
        let e = in_tx(&s, |c| revoke_perm(c, &h, owner, role, "content.view")).unwrap_err();
        assert!(matches!(e, Error::BuiltinRole(_)), "revoke {role}");
        let e = in_tx(&s, |c| create_role(c, &h, owner, role, &[])).unwrap_err();
        assert!(matches!(e, Error::BuiltinRole(_)), "recreate {role}");
    }
    // Triggers back the code up even for raw SQL on a guarded connection.
    let raw = [
        "UPDATE roles SET name = 'boss' WHERE name = 'admin'",
        "DELETE FROM roles WHERE name = 'editor'",
        "UPDATE role_perms SET revoked_at = 'x' WHERE role = 'member'",
        "DELETE FROM role_perms WHERE role = 'admin' AND perm = 'users.view'",
        "INSERT INTO role_perms (role, perm) VALUES ('member', 'content.edit')",
    ];
    for sql in raw {
        assert!(s.write(|c| c.execute(sql, [])).is_err(), "{sql}");
    }
    let m = in_tx(&s, |c| {
        create_user(c, &h, owner, "Nocturne Reader", "member")
    })
    .unwrap();
    assert!(!s.read(|c| Ok(can(c, m, "content.edit"))).unwrap().unwrap());
}

#[test]
fn custom_roles_are_named_permission_sets() {
    let (_d, s, h, owner) = setup();
    let perms = ["content.view", "comments.moderate"];
    in_tx(&s, |c| create_role(c, &h, owner, "night_shift", &perms)).unwrap();
    let u = in_tx(&s, |c| {
        create_user(c, &h, owner, "Nocturne Mod", "night_shift")
    })
    .unwrap();
    let may = |p: &str| s.read(|c| Ok(can(c, u, p))).unwrap().unwrap();
    assert!(may("comments.moderate") && !may("content.edit"));
    in_tx(&s, |c| {
        revoke_perm(c, &h, owner, "night_shift", "comments.moderate")
    })
    .unwrap();
    assert!(!may("comments.moderate"), "revoke is live");
    in_tx(&s, |c| {
        grant_perm(c, &h, owner, "night_shift", "comments.moderate")
    })
    .unwrap();
    in_tx(&s, |c| {
        grant_perm(c, &h, owner, "night_shift", "content.edit")
    })
    .unwrap();
    assert!(may("comments.moderate") && may("content.edit"));
    let e = in_tx(&s, |c| create_role(c, &h, owner, "night_shift", &[])).unwrap_err();
    assert!(matches!(e, Error::RoleExists(_)));
    let ev = h.events.lock().unwrap();
    let grants = ev
        .iter()
        .filter(|e| matches!(e, Event::PermGranted { .. }))
        .count();
    let revokes = ev
        .iter()
        .filter(|e| matches!(e, Event::PermRevoked { .. }))
        .count();
    assert_eq!((grants, revokes), (2, 1));
}

#[test]
fn no_escalation_through_custom_roles() {
    let (_d, s, h, owner) = setup();
    let admin = in_tx(&s, |c| create_user(c, &h, owner, "Nocturne Admin", "admin")).unwrap();
    let ed = in_tx(&s, |c| {
        create_user(c, &h, owner, "Nocturne Editor", "editor")
    })
    .unwrap();
    let e = in_tx(&s, |c| create_role(c, &h, admin, "root", &["*"])).unwrap_err();
    assert!(matches!(e, Error::Invalid(_)), "wildcard is owner-only");
    let e = in_tx(&s, |c| {
        create_role(c, &h, admin, "cash", &["billing.refund"])
    })
    .unwrap_err();
    assert!(
        matches!(e, Error::Forbidden(_)),
        "admin lacks billing.refund"
    );
    let e = in_tx(&s, |c| create_role(c, &h, ed, "mine", &["content.edit"])).unwrap_err();
    assert!(matches!(e, Error::Forbidden(p) if p == "roles.manage"));
    let e = in_tx(&s, |c| create_role(c, &h, owner, "Bad.Name", &[])).unwrap_err();
    assert!(matches!(e, Error::Invalid(_)));
    let n = s.read(|c| c.one::<(i64,)>("SELECT COUNT(*) FROM roles WHERE builtin = 0", []));
    assert_eq!(n.unwrap().0, 0, "refusals wrote nothing");
}
