//! The signing key. Generated on enable from OS randomness, sealed through
//! `ctx.seal("licensing")` (the vault derives the key; the plugin never holds it at rest)
//! and stored as a blob next to its public key. Only the public key is exported, as text.

use ed25519_dalek::SigningKey;
use lilith_sdk::caps::Ctx;
use zeroize::Zeroizing;

use crate::{sign, Error};

/// Seal purpose (capability `seal:licensing`).
pub const PURPOSE: &str = "licensing";

/// Ensure a signing key exists (call on enable); returns the public key text.
/// Idempotent: an existing key is kept, never replaced.
pub fn ensure<H>(ctx: &Ctx<'_, H>, now: i64) -> Result<String, Error> {
    if let Some(p) = public_key(ctx)? {
        return Ok(p);
    }
    let seal = ctx.seal(PURPOSE)?;
    let mut secret = Zeroizing::new([0u8; 32]);
    getrandom::fill(secret.as_mut())?;
    let key = SigningKey::from_bytes(&secret);
    let public = sign::public_text(&key.verifying_key());
    let sealed = seal.seal(secret.as_ref())?;
    ctx.execute(
        "INSERT INTO licensing_signers (public_key, sealed, created_at) VALUES (?1, ?2, ?3)",
        &[&public, &sealed, &now],
    )?;
    Ok(public)
}

/// The newest public key text, if licensing was enabled.
pub fn public_key<H>(ctx: &Ctx<'_, H>) -> Result<Option<String>, Error> {
    let q = "SELECT public_key FROM licensing_signers ORDER BY id DESC LIMIT 1";
    let rows: Vec<(String,)> = ctx.all(q, &[])?;
    Ok(rows.into_iter().next().map(|r| r.0))
}

/// The newest signing key and its row id (opened just for one signature).
pub(crate) fn load<H>(ctx: &Ctx<'_, H>) -> Result<(i64, SigningKey), Error> {
    let q = "SELECT id, sealed FROM licensing_signers ORDER BY id DESC LIMIT 1";
    let rows: Vec<(i64, Vec<u8>)> = ctx.all(q, &[])?;
    let (id, sealed) = rows.into_iter().next().ok_or(Error::NoSigner)?;
    let plain = Zeroizing::new(ctx.seal(PURPOSE)?.open(&sealed)?);
    let bytes: Zeroizing<[u8; 32]> =
        Zeroizing::new(plain.as_slice().try_into().map_err(|_| Error::BadSigner)?);
    Ok((id, SigningKey::from_bytes(&bytes)))
}
