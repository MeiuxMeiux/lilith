//! Client half (W6-04): offline verify bound to this machine, local features never
//! gated, and revocation applying to every new activation.

use crate::common;

use common::{Fx, NOW, PRODUCT, YEAR};
use licensing::{issue_key, lease_for, revoke, signer, Activation, Error, LeaseError, Scope};
use licensing::{Status, Terms};

#[test]
fn lease_verifies_offline_on_its_own_machine_only() {
    let fx = Fx::new();
    let ctx = fx.ctx();
    let public = signer::ensure(&ctx, NOW).unwrap();
    let k = issue_key(&ctx, (PRODUCT, "studio"), 2, NOW + YEAR, NOW).unwrap();
    let text = lease_for(&ctx, &k.key.display(), "nic-a1", Terms::default(), NOW).unwrap();
    drop(ctx); // offline from here: only the public key text and the lease text
    let here = Activation::new(&public, PRODUCT, &["nic-a1", "combined-a"]).unwrap();
    let e = here.check(&text, NOW + 60).unwrap();
    assert_eq!(
        (e.lease.device.as_str(), e.status),
        ("nic-a1", Status::Active)
    );
    // a second adapter on the same machine still binds (any one id matches)
    let more = Activation::new(&public, PRODUCT, &["nic-b9", "nic-a1"]).unwrap();
    assert!(more.check(&text, NOW + 60).is_ok());
    let other = Activation::new(&public, PRODUCT, &["nic-zz", "combined-z"]).unwrap();
    assert_eq!(other.check(&text, NOW + 60), Err(LeaseError::Device));
    let wrong = Activation::new(&public, "Other", &["nic-a1"]).unwrap();
    assert_eq!(wrong.check(&text, NOW + 60), Err(LeaseError::Product));
    assert_eq!(
        Activation::new(&public, PRODUCT, &["", ""]).err(),
        Some(LeaseError::Device)
    );
}

#[test]
fn local_features_are_open_in_every_state() {
    let fx = Fx::new();
    let public = signer::ensure(&fx.ctx(), NOW).unwrap();
    let a = Activation::new(&public, PRODUCT, &["nic-a1"]).unwrap();
    for text in [None, Some("garbage"), Some("")] {
        assert!(a.allows(Scope::Local, text, NOW));
        assert!(!a.allows(Scope::Service, text, NOW));
    }
}

#[test]
fn revocation_applies_to_new_activations() {
    let fx = Fx::new();
    let ctx = fx.ctx();
    let public = signer::ensure(&ctx, NOW).unwrap();
    let k = issue_key(&ctx, (PRODUCT, "studio"), 3, NOW + YEAR, NOW).unwrap();
    let key = k.key.display();
    let text = lease_for(&ctx, &key, "nic-a1", Terms::default(), NOW).unwrap();
    revoke(&ctx, &k.key_id, "refund", NOW + 10).unwrap();
    for device in ["nic-a1", "nic-new"] {
        let r = lease_for(&ctx, &key, device, Terms::default(), NOW + 20);
        assert!(matches!(r, Err(Error::Revoked)), "{device}: {r:?}");
    }
    // the lease already out keeps working offline until it and its grace run out
    let a = Activation::new(&public, PRODUCT, &["nic-a1"]).unwrap();
    assert!(a.allows(Scope::Service, Some(&text), NOW + 30));
    let t = Terms::default();
    let end = NOW + i64::from(t.lease_days + t.grace_days) * 86_400 + 601;
    assert_eq!(a.check(&text, end), Err(LeaseError::Expired));
    assert!(!a.allows(Scope::Service, Some(&text), end));
}
