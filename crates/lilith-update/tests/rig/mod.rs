//! Throwaway in-memory test keys and a manifest builder. No key is read or written.
#![allow(dead_code)]

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ed25519_dalek::{Signer, SigningKey, VerifyingKey};
use lilith_update::{Asset, Manifest, SIG_PREFIX};

pub const NOW: i64 = 1_800_000_000;

/// A fixed-seed test key: test-only, never a release key.
pub fn key(seed: u8) -> SigningKey {
    SigningKey::from_bytes(&[seed; 32])
}

pub fn public(k: &SigningKey) -> VerifyingKey {
    k.verifying_key()
}

pub fn sign(k: &SigningKey, raw: &[u8]) -> Vec<u8> {
    let mut msg = SIG_PREFIX.as_bytes().to_vec();
    msg.extend_from_slice(raw);
    B64.encode(k.sign(&msg).to_bytes()).into_bytes()
}

pub fn asset(url: &str, size: u64) -> Asset {
    Asset {
        os: "linux".into(),
        arch: "x86_64".into(),
        url: url.into(),
        sha256: "ab".repeat(32),
        size,
        part: String::new(),
    }
}

pub fn manifest(version: &str) -> Manifest {
    Manifest {
        channel: "stable".into(),
        version: version.into(),
        released: NOW - 60,
        expires: NOW + 86_400,
        min_from: None,
        rollout: 100,
        notes: String::new(),
        assets: vec![asset(
            "https://dl.nocturne.example/nocturne-linux.AppImage",
            1234,
        )],
    }
}

pub fn raw(m: &Manifest) -> Vec<u8> {
    serde_json::to_vec(m).unwrap()
}
