//! Proof-of-work challenges: `<nonce>.<issued_ms>.<bits>.<mac>`. The client finds a
//! decimal counter so `sha256(challenge ":" counter)` starts with `bits` zero bits.
//! Each nonce is accepted once; the replay set is pruned of expired nonces and capped.

use super::clock::Clock;
use super::key::{ct_eq, hex, Salt};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::Arc, sync::Mutex};

/// Why a PoW solution was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowReject {
    /// Malformed or forged challenge.
    Invalid,
    /// The challenge expired (or is dated in the future).
    Stale,
    /// The solution does not meet the difficulty.
    Wrong,
    /// This challenge was already used.
    Replayed,
    /// The replay set is full of live nonces; refuse rather than forget one.
    Busy,
}

/// Issues and verifies challenges.
#[derive(Clone)]
pub struct Pow {
    salt: Salt,
    clock: Arc<dyn Clock>,
    bits: u32,
    ttl_ms: u64,
    max_seen: usize,
    seen: Arc<Mutex<HashMap<String, u64>>>,
}

impl Pow {
    /// `bits` difficulty, challenges valid `ttl_ms`, at most `max_seen` live nonces.
    pub fn new(salt: Salt, clock: Arc<dyn Clock>, bits: u32, ttl_ms: u64, max_seen: usize) -> Self {
        let seen = Arc::new(Mutex::new(HashMap::new()));
        Self {
            salt,
            clock,
            bits: bits.min(64),
            ttl_ms,
            max_seen: max_seen.max(1),
            seen,
        }
    }

    fn mac(&self, body: &str) -> String {
        hex(&self.salt.digest("pow", body.as_bytes())[..16])
    }

    /// A fresh challenge string.
    pub fn issue(&self) -> String {
        let nonce = hex(uuid::Uuid::new_v4().as_bytes());
        let body = format!("{nonce}.{}.{}", self.clock.now_ms(), self.bits);
        format!("{body}.{}", self.mac(&body))
    }

    /// Live nonces held right now (for tests and metrics).
    pub fn seen_len(&self) -> usize {
        self.seen.lock().map_or(0, |s| s.len())
    }

    /// Verify `solution` for `challenge`; on success the challenge is spent.
    pub fn verify(&self, challenge: &str, solution: &str) -> Result<(), PowReject> {
        let (body, mac) = challenge.rsplit_once('.').ok_or(PowReject::Invalid)?;
        if !ct_eq(mac.as_bytes(), self.mac(body).as_bytes()) {
            return Err(PowReject::Invalid);
        }
        let mut parts = body.split('.');
        let (Some(nonce), Some(ts), Some(bits), None) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            return Err(PowReject::Invalid);
        };
        let issued: u64 = ts.parse().map_err(|_| PowReject::Invalid)?;
        let bits: u32 = bits.parse().map_err(|_| PowReject::Invalid)?;
        let now = self.clock.now_ms();
        let expires = issued.saturating_add(self.ttl_ms);
        if issued > now || now > expires {
            return Err(PowReject::Stale);
        }
        if solution.is_empty()
            || solution.len() > 20
            || !solution.bytes().all(|b| b.is_ascii_digit())
        {
            return Err(PowReject::Wrong);
        }
        if leading_zeros(challenge, solution) < bits {
            return Err(PowReject::Wrong);
        }
        let mut seen = self.seen.lock().map_err(|_| PowReject::Busy)?;
        if seen.contains_key(nonce) {
            return Err(PowReject::Replayed);
        }
        if seen.len() >= self.max_seen {
            seen.retain(|_, exp| *exp >= now);
            if seen.len() >= self.max_seen {
                return Err(PowReject::Busy);
            }
        }
        seen.insert(nonce.to_string(), expires);
        Ok(())
    }
}

pub(super) fn leading_zeros(challenge: &str, solution: &str) -> u32 {
    let mut h = Sha256::new();
    h.update(challenge.as_bytes());
    h.update(b":");
    h.update(solution.as_bytes());
    let d: [u8; 32] = h.finalize().into();
    let mut first = [0u8; 8];
    first.copy_from_slice(&d[..8]);
    u64::from_be_bytes(first).leading_zeros()
}

/// Reference solver (what the browser helper does): smallest working counter.
pub fn solve(challenge: &str) -> Option<String> {
    let bits: u32 = challenge.split('.').nth(2)?.parse().ok()?;
    (0u64..u64::MAX)
        .map(|n| n.to_string())
        .find(|s| leading_zeros(challenge, s) >= bits)
}

impl std::fmt::Debug for Pow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pow")
            .field("bits", &self.bits)
            .field("ttl_ms", &self.ttl_ms)
            .finish_non_exhaustive()
    }
}
