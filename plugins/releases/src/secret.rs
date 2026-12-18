//! Hashing and randomness for codes and grants.

use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// Code alphabet: no 0/O, 1/I/L, so codes read aloud cleanly.
const ALPHA: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";

/// SHA-256 hex of a code or grant (codes compare case-insensitively, dashes ignored).
pub fn digest(s: &str) -> String {
    let norm: String = s
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .collect::<String>()
        .to_ascii_uppercase();
    Sha256::digest(norm.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

pub(crate) fn random(n: usize) -> Result<Vec<u8>> {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).map_err(|_| Error::Bad("no randomness"))?;
    Ok(b)
}

/// A fresh code: four dash-separated groups of five (about 99 bits).
pub(crate) fn fresh_code() -> Result<String> {
    let b = random(20)?;
    let chars: Vec<char> = b
        .iter()
        .map(|x| ALPHA[usize::from(*x) % ALPHA.len()] as char)
        .collect();
    Ok(chars
        .chunks(5)
        .map(|g| g.iter().collect::<String>())
        .collect::<Vec<_>>()
        .join("-"))
}
