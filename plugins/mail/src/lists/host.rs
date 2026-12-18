//! Vault-backed [`Sealer`] (M8-04b adapter): wraps the plugin's granted
//! `seal:subscribers` handle. Keys stay in the vault (derived per plugin + purpose);
//! the plugin only ever sees ciphertext and its own plaintext.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use lilith_sdk::caps::{CapError, Ctx, Seal};

use super::Sealer;

/// Sealing purpose declared in plugin.toml as `seal:subscribers`.
pub const PURPOSE: &str = "subscribers";

/// [`Sealer`] over one granted [`Seal`] handle.
#[derive(Debug)]
pub struct VaultSealer<'a>(pub Seal<'a>);

impl<'a> VaultSealer<'a> {
    /// The handle for [`PURPOSE`]; ungranted = audited denial.
    pub fn from_ctx<H>(ctx: &Ctx<'a, H>) -> Result<Self, CapError> {
        ctx.seal(PURPOSE).map(Self)
    }
}

impl Sealer for VaultSealer<'_> {
    fn seal(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        self.0.seal(plain).map_err(|e| e.to_string())
    }

    fn open(&self, sealed: &[u8]) -> Result<Vec<u8>, String> {
        self.0.open(sealed).map_err(|e| e.to_string())
    }

    /// A failed MAC must never verify or collide: random bytes, never zeros.
    fn mac(&self, domain: &str, data: &[u8]) -> [u8; 32] {
        self.0.mac(domain, data).unwrap_or_else(|_| {
            let mut out = [0u8; 32];
            if getrandom::fill(&mut out).is_err() {
                // No randomness: a per-call counter + clock, still never a repeated value.
                static N: AtomicU64 = AtomicU64::new(1);
                let t = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default();
                out[..8].copy_from_slice(&N.fetch_add(1, Ordering::Relaxed).to_le_bytes());
                out[8..24].copy_from_slice(&t.as_nanos().to_le_bytes());
                out[24..].copy_from_slice(&[0xa5; 8]);
            }
            out
        })
    }
}
