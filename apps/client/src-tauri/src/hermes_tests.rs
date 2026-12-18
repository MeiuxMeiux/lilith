//! Installer smoke in a scratch profile (a TempDir, never the real app data folder):
//! verify a manifest signed by a throwaway in-memory test key, stage the download,
//! and prove a bad download, a rollback and a second stage write nothing over anything.

use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use lilith_update::{Asset, Error, Manifest, SIG_PREFIX};
use meiux_shell::services::Updater;
use sha2::{Digest, Sha256};

use crate::hermes::Hermes;

const NOW: i64 = 1_800_000_000;
const BYTES: &[u8] = b"nocturne installer v1.2.0";

fn test_key() -> SigningKey {
    SigningKey::from_bytes(&[7; 32])
}

fn signed(version: &str) -> (Vec<u8>, Vec<u8>) {
    let sum: String = Sha256::digest(BYTES)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let m = Manifest {
        channel: "stable".into(),
        version: version.into(),
        released: NOW - 60,
        expires: NOW + 3600,
        min_from: None,
        rollout: 100,
        notes: String::new(),
        assets: vec![Asset {
            os: std::env::consts::OS.into(),
            arch: std::env::consts::ARCH.into(),
            url: "https://dl.nocturne.example/nocturne-setup.bin".into(),
            sha256: sum,
            size: BYTES.len() as u64,
        }],
    };
    let raw = serde_json::to_vec(&m).unwrap();
    let mut msg = SIG_PREFIX.as_bytes().to_vec();
    msg.extend_from_slice(&raw);
    let sig = base64::engine::general_purpose::STANDARD.encode(test_key().sign(&msg).to_bytes());
    (raw, sig.into_bytes())
}

fn hermes(profile: &std::path::Path) -> Hermes {
    Hermes::with_keys(
        vec![test_key().verifying_key()],
        "stable",
        profile,
        "install-1",
    )
}

#[test]
fn shipped_build_has_no_key_so_updates_are_off() {
    let dir = tempfile::tempdir().unwrap();
    let h = Hermes::embedded(dir.path(), "install-1").unwrap();
    assert!(!h.status("0.0.1").configured);
    let (raw, sig) = signed("v1.2.0");
    assert_eq!(h.decide(&raw, &sig, "v0.0.1", NOW), Err(Error::NoKeys));
    assert!(h.quit_install().is_err());
}

#[test]
fn installer_smoke_stages_a_verified_download_in_a_scratch_profile() {
    let dir = tempfile::tempdir().unwrap();
    let h = hermes(dir.path());
    assert!(h.status("0.0.1").configured);
    let (raw, sig) = signed("v1.2.0");
    let offer = h.decide(&raw, &sig, "v1.1.0", NOW).unwrap();
    let path = h.stage(&offer, BYTES).unwrap();
    assert_eq!(path, dir.path().join("updates/v1.2.0/nocturne-setup.bin"));
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    assert_eq!(h.staged(), Some(path.clone()));
    let refused = h.stage(&offer, BYTES).unwrap_err();
    assert!(
        refused.contains("exists"),
        "second stage must not replace: {refused}"
    );
    assert!(h.quit_install().unwrap_err().contains("staged at"));
}

/// A crash mid-write used to leave a partial installer under the final name, failing
/// every later stage with "exists". Now only a stray `.part` can be left, and it blocks
/// nothing; a finished stage leaves no `.part` of its own.
#[test]
fn stray_part_from_a_crash_does_not_block_staging() {
    let dir = tempfile::tempdir().unwrap();
    let h = hermes(dir.path());
    let (raw, sig) = signed("v1.2.0");
    let offer = h.decide(&raw, &sig, "v1.1.0", NOW).unwrap();
    let vdir = dir.path().join("updates/v1.2.0");
    std::fs::create_dir_all(&vdir).unwrap();
    let stray = vdir.join(".nocturne-setup.bin.1.part");
    std::fs::write(&stray, b"half an inst").unwrap();
    let path = h.stage(&offer, BYTES).unwrap();
    assert_eq!(std::fs::read(&path).unwrap(), BYTES);
    let kept = std::fs::read(&stray).unwrap();
    assert_eq!(kept, b"half an inst", "stray kept");
    let all = std::fs::read_dir(&vdir).unwrap().flatten();
    let parts = all.filter(|e| e.file_name().to_string_lossy().ends_with(".part"));
    assert_eq!(parts.count(), 1, "only the stray .part remains");
}

#[test]
fn bad_download_rollback_and_wrong_key_write_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let h = hermes(dir.path());
    let (raw, sig) = signed("v1.2.0");
    let offer = h.decide(&raw, &sig, "v1.1.0", NOW).unwrap();
    assert!(h.stage(&offer, b"tampered installer bytes!").is_err());
    assert_eq!(h.decide(&raw, &sig, "v1.2.0", NOW), Err(Error::NotNewer));
    assert_eq!(
        h.decide(&raw, &sig, "v1.1.0", NOW + 3600),
        Err(Error::Expired)
    );
    let other = Hermes::with_keys(
        vec![SigningKey::from_bytes(&[8; 32]).verifying_key()],
        "stable",
        dir.path(),
        "i",
    );
    assert_eq!(
        other.decide(&raw, &sig, "v1.1.0", NOW),
        Err(Error::Signature)
    );
    assert!(!dir.path().join("updates").exists(), "nothing staged");
}

/// BETA-UPD-E2E: rc.9 -> rc.10 is offered (semver pre-release order); a truncated download
/// stages nothing; a feed rolled back to an earlier version is not taken (no downgrade).
#[test]
fn prerelease_stages_and_a_rolled_back_feed_does_not_downgrade() {
    let dir = tempfile::tempdir().unwrap();
    let h = hermes(dir.path());
    let (raw, sig) = signed("v1.3.0-rc.10");
    let offer = h.decide(&raw, &sig, "v1.3.0-rc.9", NOW).unwrap();
    assert!(
        h.stage(&offer, &BYTES[..BYTES.len() - 1]).is_err(),
        "truncated"
    );
    let path = h.stage(&offer, BYTES).unwrap();
    assert!(path.ends_with("updates/v1.3.0-rc.10/nocturne-setup.bin"));
    let (old, old_sig) = signed("v1.2.0");
    let back = h.decide(&old, &old_sig, "v1.3.0-rc.10", NOW);
    assert_eq!(back, Err(Error::NotNewer), "rolled-back feed");
}
