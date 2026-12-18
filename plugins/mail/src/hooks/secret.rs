//! The webhook path secret: 32 random bytes as hex, generated once and shown once.
//! Only its SHA-256 is stored (`mail_settings`); checks compare hashes in constant time.

use lilith_sdk::caps::{CapError, Ctx};
use sha2::{Digest, Sha256};

/// Settings key holding the hex SHA-256 of the path secret.
pub const HASH_KEY: &str = "hook_secret_sha256";

/// Generate the secret if none exists. Returns it ONCE (to show the owner); `None` when
/// a secret was already set. The plaintext is never stored or logged.
pub fn create<H>(ctx: &Ctx<'_, H>, now_ms: i64) -> Result<Option<String>, CapError> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| CapError::Backend(format!("random: {e}")))?;
    let secret = hex(&raw);
    let n = ctx.execute(
        "INSERT INTO mail_settings (key, value, updated_ms) VALUES (?1, ?2, ?3)
         ON CONFLICT (key) DO NOTHING",
        &[&HASH_KEY, &digest(&secret), &now_ms],
    )?;
    Ok((n == 1).then_some(secret))
}

/// True only when `candidate` hashes to the stored hash. No secret set = always false.
pub fn verify<H>(ctx: &Ctx<'_, H>, candidate: &str) -> Result<bool, CapError> {
    let rows: Vec<(String,)> = ctx.all(
        "SELECT value FROM mail_settings WHERE key = ?1",
        &[&HASH_KEY],
    )?;
    let Some((stored,)) = rows.into_iter().next() else {
        return Ok(false);
    };
    Ok(ct_eq(digest(candidate).as_bytes(), stored.as_bytes()))
}

fn digest(s: &str) -> String {
    hex(&Sha256::digest(s.as_bytes()))
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Constant-time over equal lengths; both sides are fixed-length hex digests.
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let diff = a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    std::hint::black_box(diff) == 0
}

#[cfg(test)]
mod tests {
    use super::ct_eq;

    #[test]
    fn ct_eq_matches_only_identical_inputs() {
        assert!(ct_eq(b"abcd", b"abcd"));
        assert!(!ct_eq(b"abcd", b"abce"));
        assert!(!ct_eq(b"abcd", b"abc"));
    }
}
