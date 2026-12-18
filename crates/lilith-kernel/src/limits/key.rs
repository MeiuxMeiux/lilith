//! Salted hashing of client identifiers. A raw IP or account id goes in, only a
//! 32-byte digest is kept; `Debug` never prints the salt or a full digest.

use sha2::{Digest, Sha256};
use std::{fmt, net::IpAddr};

/// Per-deployment secret salt. Never a literal: generate it at start or load it from
/// the vault.
#[derive(Clone)]
pub struct Salt([u8; 32]);

impl Salt {
    /// Fresh random salt from the OS RNG (two v4 UUIDs, 244 random bits).
    pub fn generate() -> Self {
        let mut b = [0u8; 32];
        b[..16].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
        b[16..].copy_from_slice(uuid::Uuid::new_v4().as_bytes());
        Self(b)
    }

    /// Salt supplied by the runtime (vault or config).
    pub fn from_bytes(bytes: [u8; 32]) -> Self {
        Self(bytes)
    }

    /// `sha256(domain | 0 | salt | data)`; the domain separates key spaces.
    pub(crate) fn digest(&self, domain: &str, data: &[u8]) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(domain.as_bytes());
        h.update([0u8]);
        h.update(self.0);
        h.update(data);
        h.finalize().into()
    }

    /// Hash a client IP. IPv6 is cut to its /64 so one host cannot rotate addresses.
    pub fn hash_ip(&self, ip: IpAddr) -> Hashed {
        match ip.to_canonical() {
            IpAddr::V4(v4) => Hashed(self.digest("ip4", &v4.octets())),
            IpAddr::V6(v6) => Hashed(self.digest("ip6", &v6.octets()[..8])),
        }
    }

    /// Hash an account id.
    pub fn hash_account(&self, id: &str) -> Hashed {
        Hashed(self.digest("acct", id.as_bytes()))
    }
}

impl fmt::Debug for Salt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Salt(..)")
    }
}

/// A salted digest used as a bucket key.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hashed(pub(crate) [u8; 32]);

impl fmt::Debug for Hashed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Hashed({}..)", hex(&self.0[..4]))
    }
}

/// Lowercase hex.
pub(crate) fn hex(bytes: &[u8]) -> String {
    use fmt::Write;
    bytes.iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    })
}

/// Constant-time equality for MAC checks.
pub(crate) fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}
