//! Exponential backoff with deterministic "equal jitter".

use sha2::{Digest, Sha256};

/// Retry delay policy: `d = min(base * 2^(attempt-1), max)`, then a jitter that puts
/// the delay in `[d/2, d]`. The jitter is derived from the job id and attempt, so
/// retries of different jobs spread out while tests stay deterministic.
#[derive(Debug, Clone, Copy)]
pub struct Backoff {
    pub base_ms: u64,
    pub max_ms: u64,
}

impl Default for Backoff {
    fn default() -> Self {
        Self {
            base_ms: 1_000,
            max_ms: 60 * 60 * 1_000,
        }
    }
}

impl Backoff {
    /// Delay before retry number `attempt` (1 = after the first failure).
    pub fn delay_ms(&self, job_id: &str, attempt: u32) -> u64 {
        let shift = attempt.saturating_sub(1).min(63);
        let d = self
            .base_ms
            .saturating_mul(1u64 << shift)
            .min(self.max_ms.max(1));
        let half = d / 2;
        let h = Sha256::digest(format!("{job_id}|{attempt}").as_bytes());
        let mut b = [0u8; 8];
        b.copy_from_slice(&h[..8]);
        half + u64::from_le_bytes(b) % (d - half + 1)
    }
}
