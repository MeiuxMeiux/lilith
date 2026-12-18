//! Size caps and one hex spelling: oversize text is refused before the signature check,
//! a signed lease with a device longer than issue allows is Malformed, and uppercase hex
//! in the signature or the public key is Malformed. Keys come from OS randomness.

use ed25519_dalek::SigningKey;
use licensing::lease::{MAX_DEVICE_BYTES, MAX_LEASE_BYTES};
use licensing::sign::{parse_public, public_text, sign, verify};
use licensing::{Lease, LeaseError, Status};

const ISSUED: i64 = 1_790_000_000;

fn key() -> SigningKey {
    let mut b = [0u8; 32];
    getrandom::fill(&mut b).unwrap();
    SigningKey::from_bytes(&b)
}

fn lease(device: &str, plan: &str) -> Lease {
    Lease {
        device: device.into(),
        expires: ISSUED + 30 * 86_400,
        grace_days: 7,
        issued: ISSUED,
        key_id: "0a1b2c3d4e5f6071".into(),
        plan: plan.into(),
        product: "Nocturne".into(),
        seats: 1,
    }
}

#[test]
fn device_at_the_cap_still_verifies() {
    let sk = key();
    let text = sign(&sk, &lease(&"d".repeat(MAX_DEVICE_BYTES), "studio"));
    let (l, st) = verify(&sk.verifying_key(), "Nocturne", &text, ISSUED).unwrap();
    assert_eq!((l.device.len(), st), (MAX_DEVICE_BYTES, Status::Active));
}

#[test]
fn signed_oversize_device_is_malformed() {
    let sk = key();
    let text = sign(&sk, &lease(&"d".repeat(MAX_DEVICE_BYTES + 1), "studio"));
    let got = verify(&sk.verifying_key(), "Nocturne", &text, ISSUED);
    assert_eq!(got, Err(LeaseError::Malformed));
    let mega = sign(&sk, &lease(&"d".repeat(1 << 20), "studio"));
    let got = verify(&sk.verifying_key(), "Nocturne", &mega, ISSUED);
    assert_eq!(got, Err(LeaseError::Malformed));
}

#[test]
fn text_over_cap_is_refused_before_the_signature_check() {
    let sk = key();
    let other = key();
    // Signed by the wrong key: past the cap it is Malformed, not Signature, so the cap
    // runs first; just under the cap the same wrong key yields Signature.
    let big = sign(&other, &lease("dev", &"p".repeat(MAX_LEASE_BYTES)));
    assert!(big.len() > MAX_LEASE_BYTES);
    let got = verify(&sk.verifying_key(), "Nocturne", &big, ISSUED);
    assert_eq!(got, Err(LeaseError::Malformed));
    let small = sign(&other, &lease("dev", "studio"));
    let got = verify(&sk.verifying_key(), "Nocturne", &small, ISSUED);
    assert_eq!(got, Err(LeaseError::Signature));
    // Garbage past the cap (no sig line at all) is Malformed too.
    let junk = "x".repeat(MAX_LEASE_BYTES + 1);
    assert_eq!(
        verify(&sk.verifying_key(), "Nocturne", &junk, ISSUED),
        Err(LeaseError::Malformed)
    );
}

#[test]
fn uppercase_signature_hex_is_malformed() {
    let sk = key();
    let text = sign(&sk, &lease("dev", "studio"));
    let (body, sig) = text.rsplit_once("\nsig:").unwrap();
    assert!(sig.bytes().any(|c| c.is_ascii_lowercase()), "sig has a-f");
    let upper = format!("{body}\nsig:{}", sig.to_ascii_uppercase());
    let got = verify(&sk.verifying_key(), "Nocturne", &upper, ISSUED);
    assert_eq!(got, Err(LeaseError::Malformed));
    assert!(verify(&sk.verifying_key(), "Nocturne", &text, ISSUED).is_ok());
}

#[test]
fn uppercase_public_key_hex_is_malformed() {
    let pk = public_text(&key().verifying_key());
    let hex = pk.strip_prefix("ed25519:").unwrap();
    assert!(parse_public(&pk).is_ok());
    let upper = format!("ed25519:{}", hex.to_ascii_uppercase());
    assert_eq!(parse_public(&upper).err(), Some(LeaseError::Malformed));
}
