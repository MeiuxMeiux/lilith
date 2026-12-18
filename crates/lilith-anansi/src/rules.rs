//! Rate and score rule shapes inside a [`crate::Policy`].

use serde::Deserialize;

/// A bucket: `burst` tokens refilled at `per_sec`.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bucket {
    /// Bucket size.
    pub burst: u32,
    /// Refill per second.
    pub per_sec: f64,
}

/// Per-guest (IP), per-subnet and all-guests caps. A guest is checked first, so one guest
/// at its cap spends nothing from the shared pool.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RatePolicy {
    /// Per client IP (IPv6 by /64).
    pub ip: Bucket,
    /// Per subnet (IPv4 /24, IPv6 /48).
    pub subnet: Bucket,
    /// All guests together.
    pub global: Bucket,
    /// Most IP or subnet keys tracked.
    pub max_keys: usize,
}

impl Default for RatePolicy {
    fn default() -> Self {
        let b = |burst, per_sec| Bucket { burst, per_sec };
        Self {
            ip: b(5, 0.05),
            subnet: b(20, 0.2),
            global: b(200, 2.0),
            max_keys: 10_000,
        }
    }
}

/// Score rules: `score >= spam` is spam, `>= suspect` suspect, else ham.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ScorePolicy {
    /// Suspect threshold.
    pub suspect: u32,
    /// Spam threshold.
    pub spam: u32,
    /// Points per link (`http://`, `https://`, `www.`).
    pub link_weight: u32,
    /// Points per listed phrase found.
    pub phrase_weight: u32,
    /// Phrases (case-insensitive substrings).
    pub phrases: Vec<String>,
    /// Blocklist: any match is spam; the reason never says which field or term.
    pub blocked: Vec<String>,
}

impl Default for ScorePolicy {
    fn default() -> Self {
        Self {
            suspect: 3,
            spam: 6,
            link_weight: 1,
            phrase_weight: 2,
            phrases: Vec::new(),
            blocked: Vec::new(),
        }
    }
}
