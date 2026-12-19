//! BETA-UPD-E2E kit: an EPHEMERAL in-memory signing key, a feed published as egress
//! replay fixtures, and a client that fetches, verifies, checks and stages `.part` -> final.
#![allow(dead_code)]
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ed25519_dalek::{Signer, SigningKey};
use lilith_egress::{replay, Capability, Egress, Registry, Request, Response, ZeroCap};
use lilith_update::{
    head::CAPABILITY, stage, verify, Asset, Error, Manifest, VerifyingKey, SIG_PREFIX,
};
use sha2::{Digest, Sha256};

pub const FEED: &str = "https://dl.nocturne.example/downloads/stable/";
pub const BYTES: &[u8] = b"nocturne installer bytes";

/// A fresh key per call: the seed comes from std's per-process random hasher keys.
pub fn ephemeral() -> SigningKey {
    let mut h = Sha256::new();
    for i in 0..4u8 {
        h.update(RandomState::new().hash_one(i).to_le_bytes());
    }
    SigningKey::from_bytes(&h.finalize().into())
}

pub fn now() -> i64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    t.unwrap().as_secs() as i64
}

pub fn manifest(version: &str) -> Vec<u8> {
    let sum: String = Sha256::digest(BYTES)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let url = format!("https://dl.nocturne.example/{version}/nocturne.AppImage");
    let asset = Asset {
        os: "linux".into(),
        arch: "x86_64".into(),
        url,
        sha256: sum,
        size: BYTES.len() as u64,
        part: String::new(),
    };
    let m = Manifest {
        channel: "stable".into(),
        version: version.into(),
        released: now() - 60,
        expires: now() + 86_400,
        min_from: None,
        rollout: 100,
        notes: String::new(),
        assets: vec![asset],
    };
    serde_json::to_vec(&m).unwrap()
}

pub fn sign(k: &SigningKey, raw: &[u8]) -> Vec<u8> {
    let msg = [SIG_PREFIX.as_bytes(), raw].concat();
    B64.encode(k.sign(&msg).to_bytes()).into_bytes()
}

/// A unique scratch dir under cargo's per-target temp dir (never the real data dir).
pub fn scratch(tag: &str) -> PathBuf {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let d = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("e2e-{tag}-{}-{n}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Publish one release as fixtures: manifest.json, its sig, and the asset `body`.
pub fn feed(tag: &str, raw: &[u8], sig: &[u8], body: &[u8]) -> Egress {
    let dir = scratch(tag);
    let m: Manifest = serde_json::from_slice(raw).unwrap();
    for (url, b) in [
        (format!("{FEED}manifest.json"), raw),
        (format!("{FEED}manifest.json.sig"), sig),
        (m.assets[0].url.clone(), body),
    ] {
        let resp = Response {
            status: 200,
            url,
            headers: vec![],
            body: b.to_vec(),
        };
        replay::save(&dir, "GET", &resp).unwrap();
    }
    let reg = Registry::new().with(Capability::new(CAPABILITY, &["dl.nocturne.example"]));
    Egress::replay(reg, Arc::new(ZeroCap), dir)
}

pub async fn get(e: &Egress, url: &str) -> Vec<u8> {
    let r = e.send(Request::get(CAPABILITY, url)).await.unwrap();
    assert_eq!(r.status, 200, "{url}");
    r.body
}

/// The client: fetch, verify, offer, fetch the asset, check, stage `.part` -> final.
pub async fn update(
    e: &Egress,
    keys: &[VerifyingKey],
    running: &str,
    profile: &Path,
) -> Result<PathBuf, Error> {
    let raw = get(e, &format!("{FEED}manifest.json")).await;
    let sig = get(e, &format!("{FEED}manifest.json.sig")).await;
    let offer = verify(&raw, &sig, keys, "stable", now())?.offer(running, "linux", "x86_64")?;
    let bytes = get(e, &offer.asset.url).await;
    offer.asset.check(&bytes)?;
    let dir = profile.join(offer.version.to_string());
    let path = stage(&dir, offer.asset.file_name().unwrap(), &bytes).unwrap();
    Ok(path)
}

pub fn staged(profile: &Path) -> usize {
    std::fs::read_dir(profile).map_or(0, |d| d.count())
}
