//! RBAC v2 lifecycle: disable makes plugin perms inert for everyone, enable restores;
//! perms_of lists exactly what the live checks allow.

use super::tests::setup;
use super::tests_v2::{count, decl, has, mail, reg, users};
use super::*;

#[test]
fn disable_makes_perms_inert_and_enable_restores() {
    let (_d, s, h, o) = setup();
    let (a, m) = users(&s, &h, o);
    reg(&s, "mail", &mail()).unwrap();
    in_tx(&s, |c| {
        create_role(c, &h, a, "mailer", &["mail.send"])?;
        set_role(c, &h, o, m, "mailer")
    })
    .unwrap();
    assert!(
        has(&s, m, "mail.send"),
        "custom role with a held plugin perm"
    );
    in_tx(&s, |c| set_plugin_active(c, "mail", false)).unwrap();
    for u in [o, a, m] {
        assert!(
            !has(&s, u, "mail.send"),
            "inert for everyone, owner included"
        );
    }
    assert!(has(&s, a, "agents.manage"), "core perms unaffected");
    let kept = s.read(|c| Ok(plugin_perms(c, "mail"))).unwrap().unwrap();
    assert_eq!(
        kept,
        vec![("mail.send".into(), false), ("mail.view".into(), false)]
    );
    let sql = "SELECT COUNT(*) FROM rbac_default_grants WHERE perm LIKE 'mail.%'";
    assert_eq!(count(&s, sql), 3, "mail grants kept");
    reg(&s, "mail", &mail()).unwrap();
    for u in [o, a, m] {
        assert!(has(&s, u, "mail.send"), "re-enable restores");
    }
}

fn list(s: &lilith_store::Store, u: Ulid) -> Vec<String> {
    s.read(|c| Ok(perms_of(c, u))).unwrap().unwrap()
}

#[test]
fn owner_star_role_perms_and_default_grants_and_inert_plugins() {
    let (_d, s, h, o) = setup();
    assert_eq!(list(&s, o), vec!["*".to_string()]);
    let (admin, member) = users(&s, &h, o);
    assert_eq!(list(&s, member), vec!["content.view".to_string()]);
    let a = list(&s, admin);
    assert!(a.contains(&"plugins.manage".to_string()) && a.contains(&"settings.edit".to_string()));
    assert!(a.windows(2).all(|w| w[0] < w[1]), "sorted and distinct");
    reg(
        &s,
        "nocturne-mail",
        &[decl("nocturne_mail.send", &["admin"])],
    )
    .unwrap();
    assert!(list(&s, admin).contains(&"nocturne_mail.send".to_string()));
    in_tx(&s, |c| set_plugin_active(c, "nocturne-mail", false)).unwrap();
    assert!(!list(&s, admin).contains(&"nocturne_mail.send".to_string()));
    for p in list(&s, admin) {
        assert!(
            s.read(|c| Ok(can(c, admin, &p))).unwrap().unwrap(),
            "{p} listed but not held"
        );
    }
}

#[test]
fn removed_and_unknown_users_hold_nothing() {
    let (_d, s, h, o) = setup();
    let (_, member) = users(&s, &h, o);
    in_tx(&s, |c| remove_user(c, &h, o, member)).unwrap();
    assert!(list(&s, member).is_empty());
    assert!(list(&s, Ulid::new()).is_empty());
}

#[test]
fn roles_and_live_users_list_for_the_people_screen() {
    let (_d, s, h, o) = setup();
    let (admin, member) = users(&s, &h, o);
    let r = s.read(|c| Ok(roles(c))).unwrap().unwrap();
    let get = |n: &str| r.iter().find(|x| x.0 == n).unwrap().1.clone();
    assert_eq!(get("owner"), vec!["*".to_string()]);
    assert_eq!(get("member"), vec!["content.view".to_string()]);
    assert!(
        get("admin").contains(&"agents.manage".to_string()),
        "v2 default grant"
    );
    in_tx(&s, |c| remove_user(c, &h, o, member)).unwrap();
    let u = s.read(|c| Ok(live_users(c))).unwrap().unwrap();
    let mut ids: Vec<Ulid> = u.iter().map(|x| x.0).collect();
    ids.sort();
    let mut want = vec![o, admin];
    want.sort();
    assert_eq!(ids, want, "removed users are not listed");
    assert_eq!(u.iter().find(|x| x.0 == admin).unwrap().2, "admin");
}

#[test]
fn active_permissions_sorted_and_drop_disabled_plugin_perms() {
    let (_d, s, _h, _o) = setup();
    reg(&s, "mail", &mail()).unwrap();
    let all = || s.read(|c| Ok(active_permissions(c))).unwrap().unwrap();
    let on = all();
    assert!(on.contains(&"mail.send".to_string()) && on.contains(&"content.view".to_string()));
    assert!(on.windows(2).all(|w| w[0] < w[1]), "sorted and distinct");
    in_tx(&s, |c| set_plugin_active(c, "mail", false)).unwrap();
    let off = all();
    assert!(
        !off.iter().any(|p| p.starts_with("mail.")),
        "disabled perms excluded"
    );
    assert!(off.windows(2).all(|w| w[0] < w[1]));
    assert_eq!(off.len() + 2, on.len(), "only the two mail perms dropped");
}
