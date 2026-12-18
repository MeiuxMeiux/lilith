//! Finishing ceremonies and rollback: foreign challenges, failed audits.

use super::tests_rig::{rig, MIN};
use super::*;

#[test]
fn finish_refuses_foreign_challenges_and_finished_owners() {
    let r = rig();
    let m = r.set.mint_setup(&r.store, &r.audit).unwrap();
    let (ch, _) = r
        .set
        .redeem_setup(&r.store, &r.audit, &m.token, "Owner")
        .unwrap();
    let resp: crate::webauthn::RegisterPublicKeyCredential = serde_json::from_value(
        serde_json::json!({"id": "", "rawId": "", "type": "public-key",
            "response": {"attestationObject": "", "clientDataJSON": ""}, "extensions": {}}),
    )
    .unwrap();
    let got = r
        .set
        .finish_setup(&r.store, &r.audit, Ulid::new(), &resp, "Key");
    assert!(matches!(got, Err(Error::NotYourCeremony)), "{got:?}");
    let got = r.set.finish_invite(&r.store, &r.audit, ch, &resp, "Key");
    assert!(matches!(got, Err(Error::NotYourCeremony)), "{got:?}");
    let got = r.set.finish_setup(&r.store, &r.audit, ch, &resp, "Key");
    assert!(matches!(got, Err(Error::Passkey(_))), "{got:?}");
    assert!(
        r.set.needs_setup(&r.store).unwrap(),
        "a failed ceremony stays resumable"
    );
}

#[test]
fn failed_audit_rolls_the_redeem_back() {
    let r = rig();
    let (_, admin, _) = r.staffed();
    let m = r
        .set
        .mint_invite(&r.store, &r.audit, admin, true, "editor", 60 * MIN)
        .unwrap();
    r.audit.1.store(true, std::sync::atomic::Ordering::SeqCst);
    assert!(r
        .set
        .redeem_invite(&r.store, &r.audit, &m.token, "W")
        .is_err());
    r.audit.1.store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(
        r.count("SELECT COUNT(*) FROM users WHERE role = 'editor'"),
        1
    );
    r.set
        .redeem_invite(&r.store, &r.audit, &m.token, "Writer")
        .unwrap();
}
