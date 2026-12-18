//! Tokens: random opt-in tokens (stored as SHA-256) and MAC-signed `id.id.mac` tokens
//! for unsubscribe and export. Signature checks are constant time.

use sha2::{Digest, Sha256};

use super::{ListError, Sealer};

const UNSUB: &str = "mail.lists.unsubscribe";
const EXPORT: &str = "mail.lists.export";
/// Signature bytes kept in a link token (128 bits).
const SIG_LEN: usize = 16;

/// 32 random bytes as hex.
pub fn random() -> Result<String, ListError> {
    let mut raw = [0u8; 32];
    getrandom::fill(&mut raw).map_err(|e| ListError::Seal(format!("random: {e}")))?;
    Ok(hex(&raw))
}

/// SHA-256 hex of an opt-in token (the only form stored).
pub fn digest(token: &str) -> String {
    hex(&Sha256::digest(token.as_bytes()))
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Keyed hash, hex, for lookup/ip columns.
pub fn keyed(s: &dyn Sealer, domain: &str, data: &[u8]) -> String {
    hex(&s.mac(domain, data))
}

/// Signed unsubscribe token for one subscription.
pub fn unsubscribe(s: &dyn Sealer, sub_id: i64, list_id: i64) -> String {
    let body = format!("{sub_id}.{list_id}");
    format!("{body}.{}", sig(s, UNSUB, &body))
}

/// Signed export token for one subscriber.
pub fn export(s: &dyn Sealer, sub_id: i64) -> String {
    let body = format!("{sub_id}");
    format!("{body}.{}", sig(s, EXPORT, &body))
}

/// Verify an unsubscribe token -> (sub_id, list_id).
pub fn check_unsubscribe(s: &dyn Sealer, token: &str) -> Result<(i64, i64), ListError> {
    let ids = check(s, UNSUB, token, 2)?;
    Ok((ids[0], ids[1]))
}

/// Verify an export token -> sub_id.
pub fn check_export(s: &dyn Sealer, token: &str) -> Result<i64, ListError> {
    Ok(check(s, EXPORT, token, 1)?[0])
}

fn sig(s: &dyn Sealer, domain: &str, body: &str) -> String {
    hex(&s.mac(domain, body.as_bytes())[..SIG_LEN])
}

fn check(s: &dyn Sealer, domain: &str, token: &str, n: usize) -> Result<Vec<i64>, ListError> {
    let (body, mac) = token.rsplit_once('.').ok_or(ListError::BadToken)?;
    let ids: Vec<i64> = body
        .split('.')
        .map(|p| p.parse::<i64>().map_err(|_| ListError::BadToken))
        .collect::<Result<_, _>>()?;
    // Re-render so "01" and "1" cannot both verify.
    let canon = ids.iter().map(i64::to_string).collect::<Vec<_>>().join(".");
    if ids.len() != n || canon != body || !ct_eq(sig(s, domain, body).as_bytes(), mac.as_bytes()) {
        return Err(ListError::BadToken);
    }
    Ok(ids)
}

/// Constant time over equal lengths.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let diff = a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    std::hint::black_box(diff) == 0
}
