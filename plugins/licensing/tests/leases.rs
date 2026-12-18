//! Server flow: enable -> issue -> lease -> verify with the public key alone; tamper,
//! revoke, seats, and the enable step staying idempotent.

use crate::common;

use common::{Fx, NOW, PRODUCT, YEAR};
use licensing::sign::{parse_public, verify};
use licensing::{issue_key, lease_for, revoke, signer, Error, LeaseError, Status, Terms};

fn setup(fx: &Fx, seats: u32) -> (String, String, String) {
    let ctx = fx.ctx();
    let public = signer::ensure(&ctx, NOW).unwrap();
    let k = issue_key(&ctx, (PRODUCT, "studio"), seats, NOW + YEAR, NOW).unwrap();
    (public, k.key.display(), k.key_id)
}

#[test]
fn lease_verifies_with_the_public_key_alone() {
    let fx = Fx::new();
    let (public, key, key_id) = setup(&fx, 2);
    let text = lease_for(&fx.ctx(), &key, "device-a", Terms::default(), NOW).unwrap();
    // Only the exported text goes to the client: no ctx, no vault.
    let pk = parse_public(&public).unwrap();
    let (l, st) = verify(&pk, PRODUCT, &text, NOW + 60).unwrap();
    assert_eq!(st, Status::Active);
    assert_eq!(
        (l.key_id.as_str(), l.device.as_str()),
        (key_id.as_str(), "device-a")
    );
    assert_eq!((l.seats, l.plan.as_str(), l.grace_days), (2, "studio", 7));
    assert_eq!(l.expires, NOW + 30 * 86_400);
    assert_eq!(verify(&pk, "Other", &text, NOW), Err(LeaseError::Product));
}

#[test]
fn every_single_flipped_byte_fails() {
    let fx = Fx::new();
    let (public, key, _) = setup(&fx, 1);
    let text = lease_for(&fx.ctx(), &key, "device-a", Terms::default(), NOW).unwrap();
    let pk = parse_public(&public).unwrap();
    for i in 0..text.len() {
        let mut b = text.clone().into_bytes();
        b[i] ^= 0x01;
        let Ok(t) = String::from_utf8(b) else {
            continue;
        };
        assert!(
            verify(&pk, PRODUCT, &t, NOW).is_err(),
            "byte {i} flipped still verified"
        );
    }
    let other = Fx::new();
    let other_pk = parse_public(&signer::ensure(&other.ctx(), NOW).unwrap()).unwrap();
    assert_eq!(
        verify(&other_pk, PRODUCT, &text, NOW),
        Err(LeaseError::Signature)
    );
}

#[test]
fn revoked_key_cannot_renew() {
    let fx = Fx::new();
    let (_, key, key_id) = setup(&fx, 1);
    let ctx = fx.ctx();
    lease_for(&ctx, &key, "device-a", Terms::default(), NOW).unwrap();
    revoke(&ctx, &key_id, "refund", NOW + 10).unwrap();
    let r = lease_for(&ctx, &key, "device-a", Terms::default(), NOW + 20);
    assert!(matches!(r, Err(Error::Revoked)), "{r:?}");
    assert!(matches!(
        revoke(&ctx, "0000", "x", NOW),
        Err(Error::UnknownKey)
    ));
    // Revocation is a row; the key and its lease rows stay.
    let q = "SELECT (SELECT COUNT(*) FROM licensing_keys), (SELECT COUNT(*) FROM licensing_leases)";
    let n: Vec<(i64, i64)> = fx.store.read(|c| c.all(q, [])).unwrap();
    assert_eq!(n, vec![(1, 1)]);
}

#[test]
fn seats_typos_and_expiry() {
    let fx = Fx::new();
    let (_, key, _) = setup(&fx, 1);
    let ctx = fx.ctx();
    let t = Terms::default();
    lease_for(&ctx, &key, "device-a", t, NOW).unwrap();
    lease_for(&ctx, &key, "device-a", t, NOW + 5).unwrap();
    assert!(matches!(
        lease_for(&ctx, &key, "device-b", t, NOW),
        Err(Error::SeatsFull)
    ));
    // Once device-a's lease and grace lapse, its seat frees up.
    let later = NOW + 38 * 86_400;
    lease_for(&ctx, &key, "device-b", t, later).unwrap();
    let typo = format!("{}X", &key[..key.len() - 1]);
    assert!(matches!(
        lease_for(&ctx, &typo, "d", t, NOW),
        Err(Error::Key(_))
    ));
    assert!(matches!(
        lease_for(&ctx, &key, "d", t, NOW + 2 * YEAR),
        Err(Error::KeyExpired)
    ));
}

#[test]
fn enable_is_idempotent_and_leasing_needs_it() {
    let fx = Fx::new();
    let ctx = fx.ctx();
    let k = issue_key(&ctx, (PRODUCT, "solo"), 1, NOW + YEAR, NOW).unwrap();
    let r = lease_for(&ctx, &k.key.display(), "d", Terms::default(), NOW);
    assert!(matches!(r, Err(Error::NoSigner)), "{r:?}");
    let a = signer::ensure(&ctx, NOW).unwrap();
    assert_eq!(signer::ensure(&ctx, NOW + 1).unwrap(), a);
    assert!(a.starts_with("ed25519:") && a.len() == 8 + 64);
}
