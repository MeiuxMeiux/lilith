//! BETA-REL-01a publish checks, before anything is stored. The release public keys are
//! read from `<data>/downloads/release-keys.pub` (one base64 Ed25519 public key per line,
//! `#` comments; placed by the owner, public material only, never a private key). No
//! file, or any bad line = no keys: publish is refused and no DB release is served.
//! A manifest is stored only when its signature verifies against those keys (same
//! [`lilith_update::verify`] the clients run), it is for this channel, unexpired, has a
//! vMAJOR.MINOR.PATCH version, and every asset URL is https.

use std::path::Path;

use lilith_update::{Error, Manifest, VerifyingKey};

/// Largest manifest accepted (same cap as the served file).
pub const MAX: usize = 256 * 1024;
/// The keys file, under `<data>/downloads/`.
pub const KEYS: &str = "release-keys.pub";
const KEYS_MAX: u64 = 4 * 1024;

/// The configured release keys; empty when the file is missing, too big or any line bad.
pub fn keys(data: &Path) -> Vec<VerifyingKey> {
    let path = data.join("downloads").join(KEYS);
    let small = std::fs::metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= KEYS_MAX);
    let Some(text) = small.then(|| std::fs::read_to_string(&path).ok()).flatten() else {
        return Vec::new();
    };
    let lines = text.lines().map(str::trim);
    let parsed: Result<Vec<_>, _> = lines
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(lilith_update::parse_key)
        .collect();
    parsed.unwrap_or_default()
}

/// The manifest's version when `text` + `sig` may be published on `channel`.
pub fn manifest(
    channel: &str,
    text: &str,
    sig: &str,
    keys: &[VerifyingKey],
) -> Result<String, &'static str> {
    if text.len() > MAX {
        return Err("manifest_too_large");
    }
    let m: Manifest = lilith_update::verify(text.as_bytes(), sig.as_bytes(), keys, channel, now())
        .map_err(|e| match e {
            Error::NoKeys => "no_release_keys",
            Error::Signature => "signature",
            Error::Channel => "channel_mismatch",
            Error::Expired => "expired",
            Error::BadVersion => "version",
            _ => "manifest_parse",
        })?;
    if m.assets.is_empty() || m.assets.iter().any(|a| !a.url.starts_with("https://")) {
        return Err("assets");
    }
    Ok(m.version)
}

/// SECURITY-REVIEW-2 D1: the manifest the page may render, only when `sig` verifies
/// against the configured keys for `channel` and it is unexpired (else the page shows
/// "no release"). Same check the clients run.
pub fn shown(data: &Path, channel: &str, raw: &[u8], sig: &[u8]) -> Option<Manifest> {
    lilith_update::verify(raw, sig, &keys(data), channel, now()).ok()
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// REL-20: an earlier release kept for rollback. Same signature and channel check as
/// [`shown`], read at its own release time, so an expired older manifest is still listed.
pub fn kept(data: &Path, channel: &str, raw: &[u8], sig: &[u8]) -> Option<Manifest> {
    let at = serde_json::from_slice::<Manifest>(raw).ok()?.released;
    lilith_update::verify(raw, sig, &keys(data), channel, at).ok()
}

/// REL-20: `<data>/downloads/release-keys.pub` as served text (public keys only), when
/// every line parses; else nothing.
pub fn keys_text(data: &Path) -> Option<String> {
    if keys(data).is_empty() {
        return None;
    }
    std::fs::read_to_string(data.join("downloads").join(KEYS)).ok()
}
