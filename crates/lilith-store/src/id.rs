//! ULIDs: 48-bit millisecond timestamp + 80 random bits, Crockford base32, 26 chars.
//! Stored as TEXT so ids sort by creation time in SQL.

use std::fmt;
use std::str::FromStr;
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};

use crate::Error;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A ULID. `Ord` follows creation time (millisecond resolution).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ulid(u128);

impl Ulid {
    /// A fresh id from the system clock and the OS random source.
    pub fn new() -> Self {
        let ms = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_millis());
        let mut r = [0u8; 16];
        // The OS RNG failing is unrecoverable for id minting; refuse loudly.
        getrandom::fill(&mut r[6..]).expect("OS random source unavailable");
        Self::from_parts(ms as u64, u128::from_be_bytes(r))
    }

    /// Build from a millisecond timestamp (low 48 bits) and randomness (low 80 bits).
    pub fn from_parts(ms: u64, rand: u128) -> Self {
        let ts = u128::from(ms & 0xFFFF_FFFF_FFFF);
        Self((ts << 80) | (rand & ((1u128 << 80) - 1)))
    }

    /// Milliseconds since the Unix epoch encoded in this id.
    pub fn timestamp_ms(self) -> u64 {
        (self.0 >> 80) as u64
    }
}

impl Default for Ulid {
    fn default() -> Self {
        Self::new()
    }
}

impl fmt::Display for Ulid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut buf = [0u8; 26];
        for (i, b) in buf.iter_mut().enumerate() {
            let shift = 5 * (25 - i);
            *b = ALPHABET[((self.0 >> shift) & 0x1F) as usize];
        }
        f.write_str(std::str::from_utf8(&buf).map_err(|_| fmt::Error)?)
    }
}

impl FromStr for Ulid {
    type Err = Error;
    fn from_str(s: &str) -> Result<Self, Error> {
        let bad = || Error::BadUlid(s.chars().take(32).collect());
        if s.len() != 26 || s.as_bytes()[0] > b'7' {
            return Err(bad());
        }
        let mut v: u128 = 0;
        for c in s.bytes() {
            let d = ALPHABET
                .iter()
                .position(|a| *a == c.to_ascii_uppercase())
                .ok_or_else(bad)?;
            v = (v << 5) | d as u128;
        }
        Ok(Self(v))
    }
}

impl ToSql for Ulid {
    fn to_sql(&self) -> rusqlite::Result<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::from(self.to_string()))
    }
}

impl FromSql for Ulid {
    fn column_result(v: ValueRef<'_>) -> FromSqlResult<Self> {
        v.as_str()?
            .parse()
            .map_err(|e| FromSqlError::Other(Box::new(e)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_order() {
        let a = Ulid::from_parts(1_700_000_000_000, 42);
        let b = Ulid::from_parts(1_700_000_000_001, 0);
        assert_eq!(a.to_string().len(), 26);
        assert_eq!(a.to_string().parse::<Ulid>().unwrap(), a);
        assert!(a < b && a.to_string() < b.to_string());
        assert_eq!(b.timestamp_ms(), 1_700_000_000_001);
    }

    #[test]
    fn rejects_garbage() {
        for s in [
            "",
            "too-short",
            "8ZZZZZZZZZZZZZZZZZZZZZZZZZ",
            "01ARZ3NDEKTSV4RRFFQ69G5FAU",
        ] {
            assert!(s.parse::<Ulid>().is_err(), "{s}");
        }
        assert!(Ulid::new() != Ulid::new());
    }
}
