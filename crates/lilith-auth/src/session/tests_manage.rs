//! Sign-out, list and revoke (scoped by live RBAC), removed users.

use super::tests_rig::*;
use super::*;

#[test]
fn sign_in_revokes_a_presented_previous_session() {
    let r = rig();
    let planted = r.sign_in(r.editor);
    let fresh =
        r.s.sign_in(&r.store, who(r.editor), "phone", Some(&planted.token))
            .unwrap();
    assert!(matches!(
        r.s.resolve(&r.store, &planted.token),
        Err(Error::Unknown)
    ));
    r.s.resolve(&r.store, &fresh.token).unwrap();
    r.s.sign_out(&r.store, &fresh.token).unwrap();
    assert!(matches!(
        r.s.resolve(&r.store, &fresh.token),
        Err(Error::Unknown)
    ));
}

#[test]
fn list_and_revoke() {
    let r = rig();
    let a = r.sign_in(r.editor);
    let b = r.sign_in(r.editor);
    let list = r.s.list(&r.store, r.editor, r.editor).unwrap();
    assert_eq!(list.len(), 2);
    r.s.revoke(&r.store, r.editor, a.id).unwrap();
    assert!(matches!(
        r.s.resolve(&r.store, &a.token),
        Err(Error::Unknown)
    ));
    let list = r.s.list(&r.store, r.admin, r.editor).unwrap();
    assert_eq!(list.iter().map(|s| s.id).collect::<Vec<_>>(), vec![b.id]);
    assert_eq!(
        r.s.revoke_all(&r.store, r.admin, r.editor, None).unwrap(),
        1
    );
    assert!(matches!(
        r.s.resolve(&r.store, &b.token),
        Err(Error::Unknown)
    ));
}

#[test]
fn revoke_is_scoped_by_live_rbac() {
    let r = rig();
    let o = r.sign_in(r.owner);
    let a = r.sign_in(r.admin);
    let refused = r.s.revoke(&r.store, r.editor, a.id);
    assert!(matches!(refused, Err(Error::Rbac(_))));
    assert!(matches!(
        r.s.revoke(&r.store, r.admin, o.id),
        Err(Error::Forbidden(_))
    ));
    assert!(r.s.list(&r.store, r.editor, r.owner).is_err());
    r.s.revoke(&r.store, r.owner, a.id).unwrap();
    assert!(matches!(
        r.s.resolve(&r.store, &a.token),
        Err(Error::Unknown)
    ));
}

#[test]
fn removed_user_and_garbage_tokens_are_unknown() {
    let r = rig();
    let i = r.sign_in(r.editor);
    crate::rbac::in_tx(&r.store, |c| {
        crate::rbac::remove_user(c, &NoAudit, r.owner, r.editor)
    })
    .unwrap();
    assert!(matches!(
        r.s.resolve(&r.store, &i.token),
        Err(Error::Unknown)
    ));
    assert!(matches!(r.s.resolve(&r.store, "nope"), Err(Error::Unknown)));
    assert!(matches!(
        r.s.resolve(&r.store, &"0".repeat(64)),
        Err(Error::Unknown)
    ));
}
