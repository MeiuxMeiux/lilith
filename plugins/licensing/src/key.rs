//! Human license keys: 25 Crockford base32 symbols in five groups of five
//! (`XXXXX-XXXXX-XXXXX-XXXXX-XXXXC`): 24 data symbols (120 random bits) plus one
//! Crockford mod-37 check symbol. Parsing ignores case and hyphens and folds
//! O -> 0, I/L -> 1. Only a hash of the normalized key is stored.

use sha2::{Digest, Sha256};

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
/// Check symbols for values 32..=36 (Crockford).
const CHECK_EXTRA: &[u8; 5] = b"*~$=U";
const DATA: usize = 24;
const HASH_DOMAIN: &[u8] = b"lilith-licensing/key\0";

/// Why a typed key was refused (never echoes the key).
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum KeyError {
    #[error("a license key has 25 symbols")]
    Length,
    #[error("a license key uses only letters and digits")]
    Symbol,
    #[error("that license key has a typo (check symbol does not match)")]
    Check,
}

/// A normalized key (25 symbols, no hyphens). Debug is redacted.
#[derive(Clone, PartialEq, Eq)]
pub struct HumanKey(String);

impl std::fmt::Debug for HumanKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("HumanKey(..)")
    }
}

impl HumanKey {
    /// A fresh key from 15 OS-random bytes.
    pub fn generate() -> Result<Self, getrandom::Error> {
        let mut b = [0u8; 15];
        getrandom::fill(&mut b)?;
        Ok(Self::from_entropy(&b))
    }

    /// The key for these 120 bits (tests use fixed bytes).
    pub fn from_entropy(b: &[u8; 15]) -> Self {
        let mut digits = Vec::with_capacity(DATA + 1);
        for chunk in b.chunks(5) {
            let mut v = chunk.iter().fold(0u64, |a, &x| (a << 8) | u64::from(x));
            let mut out = [0u8; 8];
            for o in out.iter_mut().rev() {
                *o = (v & 31) as u8;
                v >>= 5;
            }
            digits.extend_from_slice(&out);
        }
        let mut s: String = digits
            .iter()
            .map(|&d| ALPHABET[d as usize] as char)
            .collect();
        s.push(check_symbol(&digits));
        Self(s)
    }

    /// Parse what a person typed.
    pub fn parse(typed: &str) -> Result<Self, KeyError> {
        let mut digits = Vec::with_capacity(DATA + 1);
        let mut last = None;
        for c in typed.chars().filter(|c| *c != '-' && !c.is_whitespace()) {
            if digits.len() == DATA {
                if last.is_some() {
                    return Err(KeyError::Length);
                }
                last = Some(c.to_ascii_uppercase());
                continue;
            }
            digits.push(value(c).ok_or(KeyError::Symbol)?);
        }
        let last = last.ok_or(KeyError::Length)?;
        let check = check_symbol(&digits);
        let folded = value(last)
            .map(|v| ALPHABET[v as usize] as char)
            .unwrap_or(last);
        if folded != check {
            return Err(KeyError::Check);
        }
        let mut s: String = digits
            .iter()
            .map(|&d| ALPHABET[d as usize] as char)
            .collect();
        s.push(check);
        Ok(Self(s))
    }

    /// Grouped for display: five groups of five joined by hyphens.
    pub fn display(&self) -> String {
        let b = self.0.as_bytes();
        let groups: Vec<&str> = b
            .chunks(5)
            .map(|g| std::str::from_utf8(g).unwrap_or(""))
            .collect();
        groups.join("-")
    }

    /// Domain-separated sha256 of the normalized key: what the database stores.
    pub fn hash(&self) -> [u8; 32] {
        let mut h = Sha256::new();
        h.update(HASH_DOMAIN);
        h.update(self.0.as_bytes());
        h.finalize().into()
    }

    /// Public key id (first 8 hash bytes as hex); safe to show and to put in leases.
    pub fn key_id(&self) -> String {
        crate::hex(&self.hash()[..8])
    }
}

fn value(c: char) -> Option<u8> {
    let c = match c.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        c => c,
    };
    ALPHABET
        .iter()
        .position(|&a| a as char == c)
        .map(|p| p as u8)
}

fn check_symbol(digits: &[u8]) -> char {
    let r = digits
        .iter()
        .fold(0u32, |r, &d| (r * 32 + u32::from(d)) % 37) as usize;
    if r < 32 {
        ALPHABET[r] as char
    } else {
        CHECK_EXTRA[r - 32] as char
    }
}
