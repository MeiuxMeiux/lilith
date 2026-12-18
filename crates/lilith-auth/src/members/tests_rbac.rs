//! Members never pass admin RBAC; devices and profile are self-service only.

use super::tests_rig::rig;
use super::*;
use crate::rbac;

#[test]
fn a_member_session_cannot_pass_admin_rbac() {
    let r = rig();
    r.open();
    let (user, _, mut key) = r.signup("lune");
    let (_, s) = r.stepped(&mut key);
    let admin = rbac::BUILTIN.iter().find(|(n, _)| *n == "admin").unwrap().1;
    r.store
        .read(|c| {
            for p in admin.iter().copied().filter(|p| *p != "content.view") {
                let got = rbac::authorize(c, s.user, p);
                assert!(
                    matches!(got, Err(rbac::Error::Forbidden(_))),
                    "{p}: {got:?}"
                );
            }
            assert!(rbac::can(c, user, "content.view").unwrap());
            Ok(())
        })
        .unwrap();
}

#[test]
fn devices_are_self_service_through_a2_03() {
    let r = rig();
    r.open();
    let (a, pa, _) = r.signup("lune");
    let (b, _, _) = r.signup("dusk");
    let mine = r.d.list(&r.store, a, a).unwrap();
    assert_eq!(mine.len(), 1);
    r.d.label(&r.store, &r.audit, a, pa, "Phone").unwrap();
    assert_eq!(r.d.list(&r.store, a, a).unwrap()[0].label, "Phone");
    assert!(
        r.d.list(&r.store, b, a).is_err(),
        "a member cannot see another's devices"
    );
    assert!(r.d.label(&r.store, &r.audit, b, pa, "Mine").is_err());
}

#[test]
fn profile_edits_are_plain_and_scoped() {
    let r = rig();
    r.open();
    let (a, _, _) = r.signup("lune");
    let (b, _, _) = r.signup("dusk");
    let edit = ProfileEdit {
        display_name: "Lune".into(),
        bio: "<b>night</b> owl\nhello".into(),
        avatar_key: Some("avatars/lune/a.webp".into()),
    };
    r.m.edit_profile(&r.store, &r.audit, a, a, &edit).unwrap();
    let p = r.m.profile(&r.store, a).unwrap();
    assert_eq!(p.display_name, "Lune");
    assert_eq!(
        p.bio.as_deref(),
        Some("<b>night</b> owl\nhello"),
        "stored as text"
    );
    let got = r.m.edit_profile(&r.store, &r.audit, b, a, &edit);
    assert!(
        matches!(got, Err(Error::Rbac(rbac::Error::Forbidden(_)))),
        "{got:?}"
    );
    r.m.edit_profile(&r.store, &r.audit, r.admin, a, &edit)
        .unwrap();
    let bad = |f: fn(&mut ProfileEdit)| {
        let mut e = edit.clone();
        f(&mut e);
        r.m.edit_profile(&r.store, &r.audit, a, a, &e).unwrap_err()
    };
    assert!(matches!(bad(|e| e.bio = "x\u{7}".into()), Error::BadBio));
    assert!(matches!(bad(|e| e.bio = "x".repeat(501)), Error::BadBio));
    assert!(matches!(
        bad(|e| e.display_name = " ".into()),
        Error::BadName
    ));
    for k in ["https://cdn.test/a.png", "../a.png", "/abs", "a//b", "a b"] {
        let mut e = edit.clone();
        e.avatar_key = Some(k.into());
        let got = r.m.edit_profile(&r.store, &r.audit, a, a, &e);
        assert!(matches!(got, Err(Error::BadAvatar)), "{k}: {got:?}");
    }
}
