//! Single-use tokens for setup links and invites: minting and tagged hashing.

use lilith_store::Ulid;
use sha2::{Digest, Sha256};

use super::{Error, Kind, Result};

/// A fresh setup link or invite. Show `token` once; `Debug` hides it.
#[derive(Clone)]
pub struct Minted {
    pub id: Ulid,
    pub token: String,
    pub expires_ms: i64,
}

impl std::fmt::Debug for Minted {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Minted")
            .field("id", &self.id)
            .field("expires_ms", &self.expires_ms)
            .finish_non_exhaustive()
    }
}

/// `n` random bytes from the OS.
pub(crate) fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| Error::Random(e.to_string()))?;
    Ok(b)
}

/// A 256-bit random token, hex encoded.
pub(super) fn token() -> Result<String> {
    Ok(hex::encode(random::<32>()?))
}

/// Tagged SHA-256 of a token; the only form ever stored.
pub(super) fn token_hash(kind: Kind, token: &str) -> Vec<u8> {
    let mut h = Sha256::new();
    h.update(match kind {
        Kind::Setup | Kind::Recovery => b"lilith-setup-link\0".as_slice(),
        Kind::Invite => b"lilith-invite\0".as_slice(),
    });
    h.update(token.trim().as_bytes());
    h.finalize().to_vec()
}
