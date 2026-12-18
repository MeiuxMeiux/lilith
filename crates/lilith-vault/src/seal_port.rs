//! Per-plugin, per-purpose sealing (card M8-04b). The kernel's `SealPort` calls these
//! after the plugin's `seal:<purpose>` grant check; plugins never see a key.
//!
//! - Keys: HKDF-SHA256 (RFC 5869) over a vault data key, info = use + plugin + purpose
//!   (length-prefixed). Never exported, never the master, wiped on drop.
//! - Seal/open: enc key from the CURRENT data key; the blob carries its version
//!   (`[1][ver BE][nonce 24][ct||tag]`, AAD binds plugin, purpose, version), so a
//!   rotation keeps old blobs opening. Another plugin or purpose fails as `Tampered`.
//! - MAC: a separate key pinned to data key v1, so lookup hashes and signed tokens stay
//!   stable across restarts and rotations.

use zeroize::Zeroizing;

use crate::crypto::{self, KeyBytes, NONCE_LEN};
use crate::use_sigv4::hmac_sha256;
use crate::{keys, tx, Result, Vault, VaultError};

/// Largest plaintext accepted by [`Vault::seal_for`].
pub const MAX_SEALED: usize = 64 * 1024;
const FORMAT: u8 = 1;
const HEAD: usize = 1 + 4 + NONCE_LEN;
/// The data key version MAC keys derive from (never changes; rows are append-only).
const MAC_VERSION: u32 = 1;

impl Vault {
    /// Seal `plain` for `plugin`/`purpose` under the current data key.
    pub fn seal_for(&self, plugin: &str, purpose: &str, plain: &[u8]) -> Result<Vec<u8>> {
        check(plugin, purpose)?;
        if plain.len() > MAX_SEALED {
            return Err(VaultError::Invalid("sealed value must be <= 65536 bytes"));
        }
        let (v, key) = tx::read(&self.store, |c| {
            let v = keys::current_required(c)?;
            Ok((
                v,
                derive(&keys::unwrap(c, &self.master, v)?, b"enc", plugin, purpose),
            ))
        })?;
        let (nonce, ct) = crypto::seal(&key, plain, &aad(plugin, purpose, v))?;
        let mut out = Vec::with_capacity(HEAD + ct.len());
        out.push(FORMAT);
        out.extend_from_slice(&v.to_be_bytes());
        out.extend_from_slice(&nonce);
        out.extend_from_slice(&ct);
        Ok(out)
    }

    /// Open a blob sealed for exactly `plugin`/`purpose`; anything else is `Tampered`.
    pub fn open_for(&self, plugin: &str, purpose: &str, blob: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        check(plugin, purpose)?;
        if blob.len() < HEAD || blob[0] != FORMAT {
            return Err(VaultError::Tampered);
        }
        let v = u32::from_be_bytes([blob[1], blob[2], blob[3], blob[4]]);
        let key = tx::read(&self.store, |c| {
            Ok(derive(
                &keys::unwrap(c, &self.master, v)?,
                b"enc",
                plugin,
                purpose,
            ))
        })?;
        crypto::open(
            &key,
            &blob[5..HEAD],
            &blob[HEAD..],
            &aad(plugin, purpose, v),
        )
        .ok_or(VaultError::Tampered)
    }

    /// Keyed 32-byte MAC for `plugin`/`purpose`; `domain` separates uses inside it.
    pub fn mac_for(
        &self,
        plugin: &str,
        purpose: &str,
        domain: &str,
        data: &[u8],
    ) -> Result<[u8; 32]> {
        check(plugin, purpose)?;
        let key = tx::read(&self.store, |c| {
            let dek = keys::unwrap(c, &self.master, MAC_VERSION)?;
            Ok(derive(&dek, b"mac", plugin, purpose))
        })?;
        let mut msg = Zeroizing::new(Vec::with_capacity(4 + domain.len() + data.len()));
        lp(&mut msg, domain.as_bytes());
        msg.extend_from_slice(data);
        Ok(hmac_sha256(key.as_slice(), &msg))
    }
}

/// Ids are 1..=64 of `[a-z0-9_-]` (plugin ids and purposes alike).
fn check(plugin: &str, purpose: &str) -> Result<()> {
    let ok = |s: &str| {
        !s.is_empty()
            && s.len() <= 64
            && s.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b))
    };
    if ok(plugin) && ok(purpose) {
        Ok(())
    } else {
        Err(VaultError::Invalid(
            "plugin and purpose must be 1..=64 of [a-z0-9_-]",
        ))
    }
}

/// Length-prefixed (u16 BE) append, so no two (plugin, purpose) pairs encode alike.
fn lp(out: &mut Vec<u8>, s: &[u8]) {
    let n = u16::try_from(s.len()).unwrap_or(u16::MAX);
    out.extend_from_slice(&n.to_be_bytes());
    out.extend_from_slice(&s[..usize::from(n)]);
}

fn info(tag: &[u8], plugin: &str, purpose: &str) -> Vec<u8> {
    let mut i = b"lilith-vault/seal\0".to_vec();
    lp(&mut i, tag);
    lp(&mut i, plugin.as_bytes());
    lp(&mut i, purpose.as_bytes());
    i
}

/// HKDF-SHA256 extract + one expand block (32 bytes).
fn derive(dek: &KeyBytes, tag: &[u8], plugin: &str, purpose: &str) -> KeyBytes {
    let prk = Zeroizing::new(hmac_sha256(b"lilith-vault/seal-salt-v1", dek.as_slice()));
    let mut t = info(tag, plugin, purpose);
    t.push(1);
    Zeroizing::new(hmac_sha256(prk.as_slice(), &t))
}

fn aad(plugin: &str, purpose: &str, version: u32) -> Vec<u8> {
    let mut a = info(b"aad", plugin, purpose);
    a.extend_from_slice(&version.to_be_bytes());
    a
}
