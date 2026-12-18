//! Object keys: validated, relative, traversal-free; content-addressed builder.

use crate::StorageError;
use sha2::{Digest, Sha256};

/// Longest key accepted, in bytes.
pub const MAX_KEY_LEN: usize = 512;

/// A validated object key: `/`-separated segments of `[a-z0-9._-]`, no empty
/// segment, no segment starting with `.` (so no `.`/`..`), never absolute.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectKey(String);

impl ObjectKey {
    /// Parse and validate a key; traversal and absolute paths are refused.
    pub fn parse(raw: &str) -> Result<Self, StorageError> {
        let bad = |why: &'static str| StorageError::InvalidKey {
            key: raw.chars().take(64).collect(),
            why,
        };
        if raw.is_empty() {
            return Err(bad("empty"));
        }
        if raw.len() > MAX_KEY_LEN {
            return Err(bad("longer than 512 bytes"));
        }
        if raw.starts_with('/') || raw.contains('\\') || raw.contains(':') {
            return Err(bad("absolute or non-portable path"));
        }
        for seg in raw.split('/') {
            if seg.is_empty() {
                return Err(bad("empty segment"));
            }
            if seg.starts_with('.') {
                return Err(bad("segment starts with '.' (traversal or hidden)"));
            }
            let ok = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "._-".contains(c);
            if !seg.chars().all(ok) {
                return Err(bad("allowed characters are a-z 0-9 . _ -"));
            }
        }
        Ok(Self(raw.to_owned()))
    }

    /// Content-addressed key: `<class>/sha256/<first two hex>/<full hex>`.
    /// Identical bytes always map to the same key.
    pub fn content(class: &str, bytes: &[u8]) -> Result<Self, StorageError> {
        let hex = sha256_hex(bytes);
        Self::parse(&format!("{class}/sha256/{}/{hex}", &hex[..2]))
    }

    /// The key as a `/`-separated string.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Segments of the key, in order.
    pub fn segments(&self) -> impl Iterator<Item = &str> {
        self.0.split('/')
    }
}

impl std::fmt::Display for ObjectKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Lowercase hex sha256 of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    to_hex(&Sha256::digest(bytes))
}

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        s.push(HEX[usize::from(b >> 4)] as char);
        s.push(HEX[usize::from(b & 0xf)] as char);
    }
    s
}
