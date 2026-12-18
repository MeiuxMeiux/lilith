//! `Stripe-Signature` verification: `t=<unix>,v1=<hex hmac>[,v1=..]`. The tag is
//! HMAC-SHA256 over `"<t>.<raw body>"` keyed by the webhook secret. The secret stays in
//! the vault: a [`Signer`] returns only the tag (the host uses `hmac_sha256_with`).
use crate::error::PayError;

/// Five minutes either side, Stripe's own default.
pub const TOLERANCE_SECS: i64 = 300;

/// Computes the webhook tag for `msg`; the key never leaves its holder.
pub trait Signer {
    fn tag(&self, msg: &[u8]) -> Result<[u8; 32], PayError>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SigError {
    /// No `t=` or no `v1=`, or junk in them.
    Malformed,
    /// Timestamp outside the tolerance window.
    Stale,
    /// No `v1` matched.
    Mismatch,
    /// The signer could not run (secret unset): treated as a refusal.
    Unavailable,
}

fn unhex(s: &str) -> Option<[u8; 32]> {
    let b = s.as_bytes();
    if b.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, pair) in b.chunks(2).enumerate() {
        let txt = std::str::from_utf8(pair).ok()?;
        out[i] = u8::from_str_radix(txt, 16).ok()?;
    }
    Some(out)
}

/// Constant-time equality over two tags.
fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Check `header` against `body` at `now` (unix seconds). Ok means signed and fresh.
pub fn verify(signer: &dyn Signer, header: &str, body: &[u8], now: i64) -> Result<(), SigError> {
    let mut t: Option<i64> = None;
    let mut tags = Vec::new();
    for part in header.split(',') {
        match part.trim().split_once('=') {
            Some(("t", v)) => t = Some(v.parse().map_err(|_| SigError::Malformed)?),
            Some(("v1", v)) => tags.push(unhex(v).ok_or(SigError::Malformed)?),
            _ => {}
        }
    }
    let t = t.ok_or(SigError::Malformed)?;
    if tags.is_empty() {
        return Err(SigError::Malformed);
    }
    if (now - t).abs() > TOLERANCE_SECS {
        return Err(SigError::Stale);
    }
    let mut msg = format!("{t}.").into_bytes();
    msg.extend_from_slice(body);
    let want = signer.tag(&msg).map_err(|_| SigError::Unavailable)?;
    // Check every tag (no early exit) so timing does not reveal which one matched.
    let hit = tags.iter().fold(false, |acc, g| same(g, &want) | acc);
    if hit {
        Ok(())
    } else {
        Err(SigError::Mismatch)
    }
}
