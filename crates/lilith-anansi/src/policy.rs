//! The per-route policy, `policy.toml` shape:
//!
//! ```toml
//! trusted_proxies = ["127.0.0.1", "10.0.0.0/8"]
//!
//! [routes."/contact"]
//! max_bytes = 16384
//! honeypot = "website"
//! pow_bits = 0                      # 0 = off
//! pad_ms = 400
//! success_body = '{"ok":true}'
//! rate.ip = { burst = 5, per_sec = 0.1 }
//! score.suspect = 3
//! score.spam = 6
//! score.phrases = ["free money"]
//! score.blocked = ["nocturne-spam.test"]
//! ```

use crate::rules::{RatePolicy, ScorePolicy};
use serde::Deserialize;
use std::collections::HashMap;

/// Every route's policy plus the trusted proxies.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicySet {
    /// Peers whose `X-Forwarded-For` is believed: `ip` or `ip/prefix`.
    #[serde(default)]
    pub trusted_proxies: Vec<String>,
    /// Route path -> policy. Routes not listed pass through untouched.
    #[serde(default)]
    pub routes: HashMap<String, Policy>,
}

impl PolicySet {
    /// Parse a `policy.toml`.
    pub fn from_toml(text: &str) -> Result<Self, crate::Error> {
        Ok(toml::from_str(text)?)
    }
}

/// Which steps a route runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// Public form: every step, fake success on traps and spam.
    #[default]
    Form,
    /// Auth POST (JSON body): size cap and rate only.
    Auth,
}

/// One form's policy. Every field has a safe default.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Policy {
    /// `form` runs every step; `auth` runs the size cap and rate only (no traps, no
    /// score, never a fake success: a refusal on an auth route is an honest 413/429).
    pub kind: Kind,
    /// Largest body accepted, in bytes.
    pub max_bytes: usize,
    /// Hidden field that must come back empty.
    pub honeypot: String,
    /// Field carrying the signed time token.
    pub token_field: String,
    /// Field carrying the single-use nonce.
    pub nonce_field: String,
    /// Fastest plausible human submission, ms after render.
    pub min_ms: u64,
    /// Oldest token accepted, ms after render.
    pub max_ms: u64,
    /// Proof-of-work difficulty in leading zero bits; 0 = off.
    pub pow_bits: u32,
    /// Field carrying the PoW challenge.
    pub pow_field: String,
    /// Field carrying the PoW solution.
    pub pow_solution_field: String,
    /// Most live nonces (and PoW challenges) remembered for replay checks.
    pub max_live: usize,
    /// Every answer on this route takes at least this long.
    pub pad_ms: u64,
    /// Status and body of a (real or fake) success.
    pub success_status: u16,
    /// Body of a success; the handler returns the same so a fake cannot be told apart.
    pub success_body: String,
    /// Content type of a success.
    pub success_type: String,
    /// Rate limits.
    pub rate: RatePolicy,
    /// Scoring.
    pub score: ScorePolicy,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            kind: Kind::Form,
            max_bytes: 16 * 1024,
            honeypot: "website".into(),
            token_field: "_t".into(),
            nonce_field: "_n".into(),
            min_ms: 2_000,
            max_ms: 3_600_000,
            pow_bits: 0,
            pow_field: "_pc".into(),
            pow_solution_field: "_ps".into(),
            max_live: 10_000,
            pad_ms: 400,
            success_status: 200,
            success_body: "{\"ok\":true}".into(),
            success_type: "application/json".into(),
            rate: RatePolicy::default(),
            score: ScorePolicy::default(),
        }
    }
}
