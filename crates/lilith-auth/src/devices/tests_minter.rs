//! SEC-A15: a link stops working once its minter loses `users.manage` or the minting
//! session ends. SEC-A16: the sign-in session and its `device_sessions` row commit
//! together; a forced failure leaves neither.

use super::tests_rig::*;
use super::*;
use crate::webauthn::softkey::SoftKey;
use crate::webauthn::SignIn;

const ORIGIN: &str = "https://nocturne.test";

fn admin_link(r: &Rig) -> (String, AddLink) {
    let p = r.passkey(r.admin, "admin key");
    let (token, s) = r.stepped(r.admin, p);
    let link = r.d.create_link(&r.store, &r.audit, &s, r.editor).unwrap();
    (token, link)
}

fn count(r: &Rig, table: &str) -> i64 {
    let q = format!("SELECT COUNT(*) FROM {table}");
    r.store.read(|c| c.one::<(i64,)>(&q, [])).unwrap().0
}

#[test]
fn demoted_minter_link_refuses_redeem() {
    let r = rig();
    let (_, link) = admin_link(&r);
    r.store
        .write(|c| {
            rbac::set_role(c, &NoRbacAudit, r.owner, r.admin, "editor")
                .map_err(|e| lilith_store::Error::Refused(e.to_string()))
        })
        .unwrap();
    let got = r.d.redeem_link(&r.store, &link.token);
    assert!(matches!(got, Err(Error::LinkRevoked)), "{got:?}");
}

#[test]
fn ended_minting_session_refuses_redeem() {
    let r = rig();
    let (token, link) = admin_link(&r);
    r.s.sign_out(&r.store, &token).unwrap();
    let got = r.d.redeem_link(&r.store, &link.token);
    assert!(matches!(got, Err(Error::LinkRevoked)), "{got:?}");
}

#[test]
fn idle_minting_session_refuses_a_reserved_finish() {
    let r = rig();
    let (_, link) = admin_link(&r);
    let (ch, ccr) = r.d.redeem_link(&r.store, &link.token).unwrap();
    r.clock.advance(r.s.policy().idle_ms);
    let mut key = SoftKey::new("phone", ORIGIN);
    let got =
        r.d.finish_link(&r.store, &r.audit, ch, &key.register(&ccr), "Phone");
    assert!(matches!(got, Err(Error::LinkRevoked)), "{got:?}");
}

#[test]
fn revoked_between_redeem_and_finish_refuses_and_adds_nothing() {
    let r = rig();
    let (token, link) = admin_link(&r);
    let (ch, ccr) = r.d.redeem_link(&r.store, &link.token).unwrap();
    r.s.sign_out(&r.store, &token).unwrap();
    let before = count(&r, "passkeys");
    let mut key = SoftKey::new("phone", ORIGIN);
    let got =
        r.d.finish_link(&r.store, &r.audit, ch, &key.register(&ccr), "Phone");
    assert!(matches!(got, Err(Error::LinkRevoked)), "{got:?}");
    assert_eq!(count(&r, "passkeys"), before, "no passkey added");
}

#[test]
fn live_minter_still_works() {
    let r = rig();
    let (_, link) = admin_link(&r);
    let (ch, ccr) = r.d.redeem_link(&r.store, &link.token).unwrap();
    let mut key = SoftKey::new("phone", ORIGIN);
    r.d.finish_link(&r.store, &r.audit, ch, &key.register(&ccr), "Phone")
        .unwrap();
}

#[test]
fn foreign_passkey_sign_in_leaves_no_session_row() {
    let r = rig();
    let theirs = r.passkey(r.admin, "admin key");
    let who = SignIn {
        user: r.editor,
        passkey: theirs,
    };
    let got = r.d.sign_in(&r.store, who, "Nocturne laptop", None);
    assert!(matches!(got, Err(Error::UnknownDevice(_))), "{got:?}");
    assert_eq!(
        count(&r, "sessions"),
        0,
        "no session, not even a revoked one"
    );
}

#[test]
fn failed_device_link_insert_rolls_back_the_session() {
    let r = rig();
    let p = r.passkey(r.editor, "a");
    r.store
        .write(|c| {
            c.execute(
                "CREATE TRIGGER nocturne_fail BEFORE INSERT ON device_sessions
                 BEGIN SELECT RAISE(ABORT, 'forced'); END",
                [],
            )
        })
        .unwrap();
    let who = SignIn {
        user: r.editor,
        passkey: p,
    };
    let got = r.d.sign_in(&r.store, who, "Nocturne laptop", None);
    assert!(got.is_err(), "{got:?}");
    assert_eq!(count(&r, "sessions"), 0);
    assert_eq!(count(&r, "device_sessions"), 0);
}
