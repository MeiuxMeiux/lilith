//! Recovery-code hashing: argon2id with a per-code salt, constant-time compare.
//! Cost is stored per row, so raising it later never breaks older codes.

use argon2::{Algorithm, Argon2, Params, Version};
use subtle::ConstantTimeEq;

use super::{Error, Result};

/// `(memory KiB, passes)`: OWASP's argon2id baseline; tests use a tiny cost.
pub(crate) const COST: (u32, u32) = if cfg!(test) { (64, 1) } else { (19_456, 2) };

/// Crockford base32 (no I, L, O, U).
const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Selector characters (stored plain, picks the row) and total code length.
pub(super) const SELECTOR: usize = 5;
pub(super) const LEN: usize = 20;

/// argon2id of `code` under `salt` at cost `(m, t)`.
pub(crate) fn hash(code: &str, salt: &[u8], m: u32, t: u32) -> Result<[u8; 32]> {
    let params = Params::new(m, t, 1, Some(32)).map_err(|e| Error::Kdf(e.to_string()))?;
    let mut out = [0u8; 32];
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(code.as_bytes(), salt, &mut out)
        .map_err(|e| Error::Kdf(e.to_string()))?;
    Ok(out)
}

/// Constant-time equality of a derived hash and a stored one.
pub(crate) fn same(a: &[u8], b: &[u8]) -> bool {
    a.ct_eq(b).into()
}

/// A random code of [`LEN`] alphabet characters (5 bits each, uniform).
pub(super) fn code(bytes: &[u8; LEN]) -> String {
    bytes
        .iter()
        .map(|b| ALPHABET[(b & 31) as usize] as char)
        .collect()
}

/// Groups of five for display: `ABCDE-FGHJK-MNPQR-STVWX`.
pub(super) fn display(code: &str) -> String {
    let chunks: Vec<&str> = (0..code.len())
        .step_by(5)
        .map(|i| &code[i..(i + 5).min(code.len())])
        .collect();
    chunks.join("-")
}

/// Normalize typed input: drop dashes and spaces, uppercase, read O as 0 and I/L as 1.
/// `None` unless exactly [`LEN`] alphabet characters remain.
pub(super) fn normalize(input: &str) -> Option<String> {
    let s: String = input
        .chars()
        .filter(|c| !matches!(c, '-' | ' '))
        .map(|c| match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            u => u,
        })
        .collect();
    (s.len() == LEN && s.bytes().all(|b| ALPHABET.contains(&b))).then_some(s)
}
