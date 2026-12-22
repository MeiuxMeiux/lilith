//! LILITH-R3-07: the key file decides who may sign an update. Throwaway keys only.

use base64::Engine;
use ed25519_dalek::SigningKey;
use lilith_update::{parse_key, Error};
use meiux_shell::services::Updater;

use crate::hermes::{Hermes, RELEASE_KEYS};
use crate::hermes_tests::{signed, test_key, NOW};
use crate::release_keys::read;

fn line(k: &SigningKey) -> String {
    base64::engine::general_purpose::STANDARD.encode(k.verifying_key().to_bytes())
}

/// What the embedded updater of a build with this key file decides about a manifest
/// signed by [`test_key`].
fn decide(file_text: Option<&str>) -> Result<String, Error> {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("release-keys.pub");
    if let Some(t) = file_text {
        std::fs::write(&file, t).unwrap();
    }
    let keys = read(&file).unwrap();
    let keys = keys.iter().map(|k| parse_key(k).unwrap()).collect();
    let h = Hermes::with_keys(keys, "stable", dir.path(), "install-1");
    let (raw, sig) = signed("v1.2.0");
    h.decide(&raw, &sig, "v1.1.0", NOW)
        .map(|o| o.version.to_string())
}

#[test]
fn only_a_key_in_the_file_may_sign() {
    let other = SigningKey::from_bytes(&[8; 32]);
    let (mine, theirs) = (line(&test_key()), line(&other));
    let good = format!("# ours\n{mine}\n");
    assert_eq!(decide(Some(&good)).unwrap(), "v1.2.0");
    assert_eq!(
        decide(Some(&format!("{theirs}\n{mine}\n"))).unwrap(),
        "v1.2.0"
    );
    assert_eq!(decide(Some(&theirs)), Err(Error::Signature));
    assert_eq!(decide(Some("# none yet\n")), Err(Error::NoKeys));
    assert_eq!(decide(None), Err(Error::NoKeys));
}

#[test]
fn a_bad_key_file_stops_the_build() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("release-keys.pub");
    let mine = line(&test_key());
    for bad in [
        "not a key".to_string(),
        format!("{mine}\nAAAA"),
        "-----BEGIN PRIVATE KEY-----".to_string(),
        "#".repeat(5000),
    ] {
        std::fs::write(&file, &bad).unwrap();
        assert!(read(&file).is_err(), "{:.40}", bad);
    }
}

/// Holds with and without a key, so key day changes no test.
#[test]
fn updates_are_on_exactly_when_this_build_has_a_key() {
    let dir = tempfile::tempdir().unwrap();
    let h = Hermes::embedded(dir.path(), "install-1").unwrap();
    let keys = RELEASE_KEYS.to_vec();
    assert_eq!(h.status("0.0.1").configured, !keys.is_empty());
    if keys.is_empty() {
        let (raw, sig) = signed("v1.2.0");
        assert_eq!(h.decide(&raw, &sig, "v0.0.1", NOW), Err(Error::NoKeys));
    }
    assert!(h.quit_install().is_err());
}
