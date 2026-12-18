//! RBAC v2: plugin permissions, default grants, disable/enable, v1 frozen (temp dbs).

use lilith_store::{Store, Ulid};

use super::tests::{setup, Rec};
use super::*;

/// v1 as shipped before A2-10; a changed checksum would brick every existing install.
const V1_SUM: &str = "cca0433df8e5de4aa8935e8c9b3c55ad7eca67c03787ecfd79fae89fc718f3db";

pub(super) fn decl(id: &str, roles: &[&str]) -> PermDecl {
    let default_roles = roles.iter().map(|r| r.to_string()).collect();
    PermDecl {
        id: id.into(),
        default_roles,
    }
}

pub(super) fn mail() -> Vec<PermDecl> {
    vec![
        decl("mail.send", &["admin"]),
        decl("mail.view", &["admin", "support"]),
    ]
}

pub(super) fn users(s: &Store, h: &Rec, o: Ulid) -> (Ulid, Ulid) {
    in_tx(s, |c| {
        let a = create_user(c, h, o, "Nocturne Admin", "admin")?;
        Ok((a, create_user(c, h, o, "Nocturne Member", "member")?))
    })
    .unwrap()
}

pub(super) fn has(s: &Store, u: Ulid, p: &str) -> bool {
    s.read(|c| Ok(can(c, u, p))).unwrap().unwrap()
}

pub(super) fn reg(s: &Store, plugin: &str, d: &[PermDecl]) -> Result<()> {
    in_tx(s, |c| register_plugin(c, plugin, d))
}

pub(super) fn count(s: &Store, sql: &str) -> i64 {
    s.read(|c| c.one::<(i64,)>(sql, [])).unwrap().0
}

#[test]
fn v1_checksum_is_unchanged_and_v2_follows() {
    let m = migrations().unwrap();
    assert_eq!(m.len(), 4, "v3 (W3-04a) and v4 (W3-04b) follow v2");
    assert_eq!(m[0].checksum(), V1_SUM);
}

#[test]
fn frozen_builtin_triggers_still_fire() {
    let (_d, s, _h, _o) = setup();
    for sql in [
        "INSERT INTO role_perms (role, perm) VALUES ('admin', 'mail.send')",
        "UPDATE roles SET builtin = 0 WHERE name = 'admin'",
        "UPDATE role_perms SET revoked_at = 'x' WHERE role = 'member'",
        "DELETE FROM rbac_default_grants WHERE role = 'admin'",
        "DELETE FROM rbac_permissions WHERE id = 'agents.manage'",
        "UPDATE rbac_permissions SET active = 0 WHERE id = 'agents.manage'",
        "INSERT INTO rbac_default_grants (role, perm) VALUES ('owner', 'agents.manage')",
    ] {
        let got = s.write(|c| c.execute(sql, []).map(|_| ()));
        assert!(got.is_err(), "{sql} should abort");
    }
}

#[test]
fn core_agents_manage_goes_to_admin_by_default() {
    let (_d, s, h, o) = setup();
    let (a, m) = users(&s, &h, o);
    assert!(has(&s, o, "agents.manage") && has(&s, a, "agents.manage"));
    assert!(!has(&s, m, "agents.manage"));
}

#[test]
pub(super) fn declared_mail_perms_reach_admin_not_member() {
    let (_d, s, h, o) = setup();
    let (a, m) = users(&s, &h, o);
    assert!(!has(&s, a, "mail.send"), "nothing before registration");
    reg(&s, "mail", &mail()).unwrap();
    reg(&s, "mail", &mail()).unwrap();
    assert!(has(&s, a, "mail.send") && has(&s, a, "mail.view") && has(&s, o, "mail.send"));
    assert!(!has(&s, m, "mail.send") && !has(&s, m, "mail.view"));
    in_tx(&s, |c| set_role(c, &h, o, m, "admin")).unwrap();
    assert!(
        has(&s, m, "mail.send"),
        "live: a role change applies at once"
    );
}

#[test]
fn foreign_star_core_and_owner_declarations_are_refused() {
    let (_d, s, _h, _o) = setup();
    reg(&s, "mail", &mail()).unwrap();
    let not_yours = [
        ("community", decl("mail.send", &[])),
        ("community", decl("*", &[])),
        ("community", decl("users.manage", &[])),
        ("audit", decl("audit.view", &[])),
        ("agents", decl("agents.purge", &[])),
        ("mail-x", decl("mail.x", &[])),
    ];
    for (p, d) in not_yours {
        let got = reg(&s, p, std::slice::from_ref(&d));
        assert!(
            matches!(got, Err(Error::PermNotYours(_))),
            "{p} {d:?}: {got:?}"
        );
    }
    for roles in [&["owner"][..], &["nocturne_custom"], &["admin", "owner"]] {
        let got = reg(&s, "community", &[decl("community.moderate", roles)]);
        assert!(
            matches!(got, Err(Error::Invalid(_) | Error::UnknownRole(_))),
            "{got:?}"
        );
    }
    let got = reg(
        &s,
        "community",
        &[decl("community.ok", &[]), decl("mail.view", &[])],
    );
    assert!(got.is_err());
    let sql = "SELECT COUNT(*) FROM rbac_permissions WHERE owner <> 'core'";
    assert_eq!(count(&s, sql), 2, "refusals write nothing");
}
