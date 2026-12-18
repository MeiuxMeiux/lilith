use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use ed25519_dalek::{Signature, VerifyingKey};

use crate::{Error, Manifest, Version, SIG_PREFIX};

/// Longest a signed manifest may live (`expires - released`): a frozen mirror can replay
/// a manifest at most this long. No config knob, on purpose.
pub const MAX_LIFE_SECS: i64 = 30 * 86_400;
/// How far `released` may sit ahead of the local clock before it is refused.
pub const CLOCK_SKEW_SECS: i64 = 5 * 60;

/// Read one embedded public key (base64 of the 32 raw bytes).
pub fn parse_key(b64: &str) -> Result<VerifyingKey, Error> {
    let raw = B64.decode(b64.trim()).map_err(|_| Error::BadKey)?;
    let bytes: [u8; 32] = raw.try_into().map_err(|_| Error::BadKey)?;
    VerifyingKey::from_bytes(&bytes).map_err(|_| Error::BadKey)
}

/// Check `sig` (base64) over [`SIG_PREFIX`] + `raw` against any of `keys`, then parse
/// and check channel, expiry (`now` in unix seconds), lifetime cap, release date not in
/// the future (beyond [`CLOCK_SKEW_SECS`]) and the version shape.
pub fn verify(
    raw: &[u8],
    sig: &[u8],
    keys: &[VerifyingKey],
    channel: &str,
    now: i64,
) -> Result<Manifest, Error> {
    if keys.is_empty() {
        return Err(Error::NoKeys);
    }
    let text = std::str::from_utf8(sig).map_err(|_| Error::Signature)?;
    let bytes = B64.decode(text.trim()).map_err(|_| Error::Signature)?;
    let sig = Signature::from_slice(&bytes).map_err(|_| Error::Signature)?;
    let mut msg = Vec::with_capacity(SIG_PREFIX.len() + raw.len());
    msg.extend_from_slice(SIG_PREFIX.as_bytes());
    msg.extend_from_slice(raw);
    if !keys.iter().any(|k| k.verify_strict(&msg, &sig).is_ok()) {
        return Err(Error::Signature);
    }
    let m: Manifest = serde_json::from_slice(raw).map_err(|e| Error::Parse(e.to_string()))?;
    if m.channel != channel {
        return Err(Error::Channel);
    }
    if now >= m.expires {
        return Err(Error::Expired);
    }
    if m.expires.saturating_sub(m.released) > MAX_LIFE_SECS {
        return Err(Error::LifeTooLong);
    }
    if m.released > now.saturating_add(CLOCK_SKEW_SECS) {
        return Err(Error::FromFuture);
    }
    if m.rollout > 100 {
        return Err(Error::BadRollout);
    }
    Version::parse(&m.version)?;
    if let Some(min) = &m.min_from {
        Version::parse(min)?;
    }
    Ok(m)
}
