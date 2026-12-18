//! BETA-REL-01a test fixture shared by downloads_releases.rs and downloads_rollback.rs.
//! SEC2-C2: verify caps a manifest's life at 30 days against the wall clock, so manifests
//! are signed at test time (released = now - 60, expires = now + 1 day) with a fixed-seed
//! throwaway key that lives only in memory. PUB is that key's public half.
#![allow(dead_code)]

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ed25519_dalek::{Signer, SigningKey};
use std::sync::OnceLock;

pub const PUB: &str = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=";
const VERSIONS: [&str; 3] = ["v1.0.0", "v1.1.0", "v1.2.0"];

/// One clock reading per test process, so a manifest and its sig always match.
fn released() -> i64 {
    static AT: OnceLock<i64> = OnceLock::new();
    *AT.get_or_init(|| {
        let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        t.unwrap().as_secs() as i64 - 60
    })
}

pub fn manifest(version: &str) -> String {
    let (at, until) = (released(), released() + 60 + 86_400);
    format!(
        r#"{{"channel":"stable","version":"{version}","released":{at},"expires":{until},
"assets":[{{"os":"linux","arch":"x86_64","url":"https://dl.nocturne.example/{version}.AppImage",
"sha256":"abababababababababababababababababababababababababababababababab","size":1048576}}]}}"#
    )
}

pub fn sig(version: &str) -> &'static str {
    static SIGS: OnceLock<Vec<(&'static str, String)>> = OnceLock::new();
    let all = SIGS.get_or_init(|| {
        let key = SigningKey::from_bytes(&[7; 32]);
        assert_eq!(B64.encode(key.verifying_key().to_bytes()), PUB);
        let sign = |v: &str| {
            let msg = format!("{}{}", lilith_update::SIG_PREFIX, manifest(v));
            B64.encode(key.sign(msg.as_bytes()).to_bytes())
        };
        VERSIONS.iter().map(|v| (*v, sign(v))).collect()
    });
    &all.iter().find(|s| s.0 == version).unwrap().1
}

pub fn signed(version: &str, sig: &str) -> String {
    serde_json::json!({ "manifest": manifest(version), "sig": sig }).to_string()
}

pub fn body(version: &str) -> String {
    signed(version, sig(version))
}

pub fn keys(r: &super::rig::Rig, text: &str) {
    let dir = r.booted.state.data.join("downloads");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("release-keys.pub"), text).unwrap();
}

pub const URL: &str = "/admin/api/downloads/releases/stable";

pub async fn served(r: &super::rig::Rig) -> String {
    let (code, _, b) = r
        .call("GET", "/downloads/stable/manifest.json", None, false, None)
        .await;
    assert_eq!(code, 200);
    b
}
