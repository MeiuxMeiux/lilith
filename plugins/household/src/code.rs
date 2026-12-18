//! Pickup codes: 10 characters from an unambiguous alphabet, shown once. Only a keyed
//! MAC (vault key, domain `pickup-code`) is stored. Verify compares against every active
//! pickup of the household with a constant-time equality and no early exit; failed tries
//! are rate-limited per staff member ([`MAX_FAILS`] per [`WINDOW_MS`]).

use lilith_store::params;

use crate::access::{put, Kind};
use crate::model::{Error, Result};
use crate::Household;

/// No 0/O, 1/I/L: read aloud or typed from a phone without mix-ups.
const ALPHABET: &[u8] = b"23456789ABCDEFGHJKMNPQRSTUVWXYZ";
pub const LEN: usize = 10;
pub const MAX_FAILS: i64 = 5;
pub const WINDOW_MS: i64 = 60_000;

/// A fresh random code (rejection sampling keeps the alphabet uniform).
pub(crate) fn fresh() -> Result<String> {
    let mut out = String::with_capacity(LEN);
    let limit = 256 - (256 % ALPHABET.len());
    while out.len() < LEN {
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).map_err(|e| Error::Seal(format!("random: {e}")))?;
        for x in b {
            if (x as usize) < limit && out.len() < LEN {
                out.push(ALPHABET[x as usize % ALPHABET.len()] as char);
            }
        }
    }
    Ok(out)
}

/// Normalise what staff typed: uppercase, spaces and dashes dropped.
pub fn normal(code: &str) -> String {
    code.chars()
        .filter(|c| !c.is_whitespace() && *c != '-')
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// Equal-length byte equality with no data-dependent branch.
pub fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let diff = a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
    std::hint::black_box(diff) == 0
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Household {
    /// The stored form of a code.
    pub(crate) fn code_hash(&self, code: &str) -> Result<String> {
        let mac = self
            .sealer
            .mac("pickup-code", normal(code).as_bytes())
            .map_err(Error::Seal)?;
        Ok(hex(&mac))
    }

    /// Staff at pickup: does `code` match an active pickup person of `dependent`'s
    /// household? Returns the pickup id and name. Every try is logged; a miss counts
    /// against `actor`'s window, and a full window refuses before comparing.
    pub fn verify_code(
        &self,
        actor: &str,
        dependent: &str,
        code: &str,
    ) -> Result<(String, String)> {
        let now = self.now();
        let want = self.code_hash(code)?;
        let hit = self.db.write(|c| {
            let (fails,) = c.one::<(i64,)>(
                "SELECT COUNT(*) FROM household_code_fails WHERE actor = ?1 AND at > ?2",
                params![actor, now - WINDOW_MS],
            )?;
            if fails >= MAX_FAILS {
                return Ok(Err(Error::Limited));
            }
            let rows: Vec<(String, String, String)> = c.all(
                "SELECT p.id, p.name, p.code_hash FROM household_pickups p \
                 JOIN household_dependents d ON d.guardian_user = p.guardian_user \
                 WHERE d.id = ?1 AND p.active = 1 ORDER BY p.id",
                [dependent],
            )?;
            let mut hit = None;
            for (id, name, hash) in rows {
                if ct_eq(hash.as_bytes(), want.as_bytes()) {
                    hit = Some((id, name));
                }
            }
            let action = if hit.is_some() {
                "pickup.verify.ok"
            } else {
                "pickup.verify.miss"
            };
            put(c, now, actor, dependent, action, Kind::View, "")?;
            if hit.is_none() {
                c.execute(
                    "INSERT INTO household_code_fails (actor, at) VALUES (?1, ?2)",
                    params![actor, now],
                )?;
                c.execute(
                    "DELETE FROM household_code_fails WHERE at < ?1",
                    [now - WINDOW_MS * 60],
                )?;
            }
            Ok(Ok(hit))
        })??;
        hit.ok_or(Error::Unknown)
    }
}
