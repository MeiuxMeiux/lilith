//! Rollout buckets: an install lands in bucket 0..100 from sha256(install id, version),
//! so each release reshuffles who goes first, and one install always gets the same answer.

use sha2::{Digest, Sha256};

/// The install's bucket for this version, 0..100.
pub fn bucket(install_id: &str, version: &str) -> u8 {
    let mut h = Sha256::new();
    h.update(b"lilith-rollout-v1\n");
    h.update(install_id.as_bytes());
    h.update(b"\n");
    h.update(version.as_bytes());
    let d = h.finalize();
    let n = u64::from_be_bytes([d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7]]);
    (n % 100) as u8
}

/// Whether this install is offered `version` at `percent` (0 = nobody, 100 = everybody).
pub fn in_rollout(install_id: &str, version: &str, percent: u8) -> bool {
    bucket(install_id, version) < percent.min(100)
}
