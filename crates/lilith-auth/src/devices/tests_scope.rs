//! Live RBAC scoping: another user's devices stay untouchable.

use axum::http::StatusCode;

use super::tests_rig::*;
use super::*;

#[test]
fn another_users_device_cannot_be_touched() {
    let r = rig();
    let (o1, o2) = (r.passkey(r.owner, "o1"), r.passkey(r.owner, "o2"));
    let (a1, a2) = (r.passkey(r.admin, "a1"), r.passkey(r.admin, "a2"));
    let e1 = r.passkey(r.editor, "e1");
    let forbidden = |e: Error| {
        matches!(
            e,
            Error::Rbac(rbac::Error::Forbidden(_)) | Error::Forbidden(_)
        )
    };
    let (_, ed) = r.stepped(r.editor, e1);
    assert!(forbidden(
        r.d.label(&r.store, &r.audit, r.editor, a1, "x")
            .unwrap_err()
    ));
    assert!(forbidden(
        r.d.remove(&r.store, &r.audit, &ed, a2).unwrap_err()
    ));
    assert!(forbidden(
        r.d.list(&r.store, r.editor, r.admin).unwrap_err()
    ));
    let (_, ad) = r.stepped(r.admin, a1);
    assert!(forbidden(
        r.d.label(&r.store, &r.audit, r.admin, o1, "x").unwrap_err()
    ));
    assert!(forbidden(
        r.d.remove(&r.store, &r.audit, &ad, o2).unwrap_err()
    ));
    assert_eq!(Error::Forbidden("x").status().0, StatusCode::FORBIDDEN);
    assert!(r.events().is_empty());
    assert_eq!(r.d.list(&r.store, r.owner, r.admin).unwrap().len(), 2);
}

#[test]
fn sign_in_with_a_foreign_passkey_issues_nothing() {
    let r = rig();
    let theirs = r.passkey(r.admin, "admin key");
    let who = crate::webauthn::SignIn {
        user: r.editor,
        passkey: theirs,
    };
    let e = r.d.sign_in(&r.store, who, "x", None).unwrap_err();
    assert!(matches!(e, Error::UnknownDevice(_)));
    assert!(r.s.list(&r.store, r.editor, r.editor).unwrap().is_empty());
}
