mod rig;

use lilith_update::{parse_key, verify, Error};
use rig::{key, manifest, public, raw, sign, NOW};

fn check(m_raw: &[u8], sig: &[u8]) -> Result<lilith_update::Manifest, Error> {
    verify(m_raw, sig, &[public(&key(1))], "stable", NOW)
}

#[test]
fn good_manifest_verifies() {
    let r = raw(&manifest("v1.2.0"));
    let m = check(&r, &sign(&key(1), &r)).unwrap();
    assert_eq!(m.version, "v1.2.0");
}

#[test]
fn second_key_in_the_list_also_verifies() {
    let r = raw(&manifest("v1.2.0"));
    let keys = [public(&key(9)), public(&key(1))];
    assert!(verify(&r, &sign(&key(1), &r), &keys, "stable", NOW).is_ok());
}

#[test]
fn no_keys_means_updates_off() {
    let r = raw(&manifest("v1.2.0"));
    assert_eq!(
        verify(&r, &sign(&key(1), &r), &[], "stable", NOW),
        Err(Error::NoKeys)
    );
}

#[test]
fn bad_signature_is_refused() {
    let r = raw(&manifest("v1.2.0"));
    let mut tampered = r.clone();
    let at = tampered.iter().position(|&b| b == b'2').unwrap();
    tampered[at] = b'9';
    assert_eq!(check(&tampered, &sign(&key(1), &r)), Err(Error::Signature));
    assert_eq!(check(&r, b"not base64 !!"), Err(Error::Signature));
    assert_eq!(check(&r, b"AAAA"), Err(Error::Signature));
}

#[test]
fn wrong_key_is_refused() {
    let r = raw(&manifest("v1.2.0"));
    assert_eq!(check(&r, &sign(&key(2), &r)), Err(Error::Signature));
}

#[test]
fn signature_without_the_prefix_is_refused() {
    use base64::Engine;
    use ed25519_dalek::Signer;
    let r = raw(&manifest("v1.2.0"));
    let bare = base64::engine::general_purpose::STANDARD.encode(key(1).sign(&r).to_bytes());
    assert_eq!(check(&r, bare.as_bytes()), Err(Error::Signature));
}

#[test]
fn expired_manifest_is_refused() {
    let mut m = manifest("v1.2.0");
    m.expires = NOW;
    let r = raw(&m);
    assert_eq!(check(&r, &sign(&key(1), &r)), Err(Error::Expired));
}

#[test]
fn other_channel_is_refused() {
    let mut m = manifest("v1.2.0");
    m.channel = "beta".into();
    let r = raw(&m);
    assert_eq!(check(&r, &sign(&key(1), &r)), Err(Error::Channel));
}

#[test]
fn bad_fields_are_refused_after_a_good_signature() {
    let mut m = manifest("1.2.0");
    let r = raw(&m);
    assert_eq!(check(&r, &sign(&key(1), &r)), Err(Error::BadVersion));
    m.version = "v1.2.0".into();
    m.rollout = 101;
    let r = raw(&m);
    assert_eq!(check(&r, &sign(&key(1), &r)), Err(Error::BadRollout));
    let junk = br#"{"channel":"stable","extra":1}"#;
    assert!(matches!(
        check(junk, &sign(&key(1), junk)),
        Err(Error::Parse(_))
    ));
}

#[test]
fn embedded_key_parses_from_base64_only() {
    use base64::Engine;
    let b64 = base64::engine::general_purpose::STANDARD.encode(public(&key(1)).to_bytes());
    assert_eq!(parse_key(&b64).unwrap(), public(&key(1)));
    assert_eq!(parse_key("AAAA"), Err(Error::BadKey));
}
