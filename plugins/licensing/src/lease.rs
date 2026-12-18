//! The lease: canonical JSON (keys sorted, no whitespace, integers only, minimal string
//! escapes) so signer and client agree on the exact bytes. Times are unix seconds.
//! [`Lease::status`] applies clock skew (+-10 min) and the grace window.

use serde::Deserialize;

/// Clock skew tolerated between server and client, both directions.
pub const SKEW_SECS: i64 = 600;
pub const DAY_SECS: i64 = 86_400;
/// Longest device id issue accepts; a signed lease with a longer one is Malformed.
pub const MAX_DEVICE_BYTES: usize = 128;
/// Whole lease text cap, checked before any parsing or signature work.
pub const MAX_LEASE_BYTES: usize = 4096;

/// What a lease grants. Field order here is the canonical (sorted) key order.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lease {
    pub device: String,
    pub expires: i64,
    pub grace_days: u32,
    pub issued: i64,
    pub key_id: String,
    pub plan: String,
    pub product: String,
    pub seats: u32,
}

/// Where a lease stands at a given time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Active,
    /// Past `expires` but inside the grace window: the app works and asks to renew.
    Grace,
}

/// Why a lease is not usable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LeaseError {
    #[error("lease text is malformed")]
    Malformed,
    #[error("lease signature does not verify")]
    Signature,
    #[error("lease is for another product")]
    Product,
    #[error("lease is not valid yet (check the device clock)")]
    NotYet,
    #[error("lease and its grace period have ended")]
    Expired,
    #[error("lease is for another device")]
    Device,
}

impl Lease {
    /// The exact bytes that get signed.
    pub fn canonical(&self) -> String {
        format!(
            "{{\"device\":{},\"expires\":{},\"grace_days\":{},\"issued\":{},\"key_id\":{},\
             \"plan\":{},\"product\":{},\"seats\":{}}}",
            esc(&self.device),
            self.expires,
            self.grace_days,
            self.issued,
            esc(&self.key_id),
            esc(&self.plan),
            esc(&self.product),
            self.seats
        )
    }

    /// Parse canonical bytes; anything not byte-identical to its re-rendering is refused.
    pub fn from_canonical(body: &str) -> Result<Self, LeaseError> {
        if body.len() > MAX_LEASE_BYTES {
            return Err(LeaseError::Malformed);
        }
        let l: Lease = serde_json::from_str(body).map_err(|_| LeaseError::Malformed)?;
        if l.device.len() > MAX_DEVICE_BYTES || l.canonical() != body {
            return Err(LeaseError::Malformed);
        }
        Ok(l)
    }

    /// Last second (inclusive, before skew) the grace window covers.
    pub fn grace_end(&self) -> i64 {
        self.expires
            .saturating_add(i64::from(self.grace_days).saturating_mul(DAY_SECS))
    }

    /// Status at `now`, tolerating [`SKEW_SECS`] on every boundary.
    pub fn status(&self, now: i64) -> Result<Status, LeaseError> {
        if now.saturating_add(SKEW_SECS) < self.issued {
            Err(LeaseError::NotYet)
        } else if now <= self.expires.saturating_add(SKEW_SECS) {
            Ok(Status::Active)
        } else if now <= self.grace_end().saturating_add(SKEW_SECS) {
            Ok(Status::Grace)
        } else {
            Err(LeaseError::Expired)
        }
    }
}

/// JSON string with minimal escapes: `"`, `\` and control characters only.
fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => o.push_str(&format!("\\u{:04x}", c as u32)),
            c => o.push(c),
        }
    }
    o.push('"');
    o
}
