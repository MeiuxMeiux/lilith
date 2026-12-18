//! Beta codes and download grants. A code is shown once when minted and stored only as
//! SHA-256 hex; revoking sets `revoked_at` (never a delete). A good code mints a grant:
//! a random token, also stored hashed, good for [`GRANT_MS`] and only while its code is
//! live, that download links carry so the code itself never sits in a URL.

pub use crate::secret::digest;
use crate::secret::{fresh_code, random};
use crate::{Error, Result, Shelf};

/// How long a download grant lasts (one hour).
pub const GRANT_MS: i64 = 3_600_000;
/// Longest code label kept (characters).
pub const MAX_LABEL: usize = 80;
/// Longest code accepted at the unlock form (bytes); longer input never hits the store.
pub const MAX_CODE: usize = 64;

/// One code as the admin sees it: label, fingerprint (first 8 hex of the hash), state.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CodeView {
    pub label: String,
    pub fingerprint: String,
    pub created_at: i64,
    pub revoked: bool,
}

/// The 8-hex fingerprint of a code (what [`CodeView`] lists and revoke takes).
pub fn fingerprint(code: &str) -> String {
    digest(code)[..8].to_string()
}

impl Shelf {
    /// Mint a code; the plain code is returned here once and never again.
    pub fn mint_code(&self, label: &str) -> Result<String> {
        let label = label.trim();
        if label.is_empty() || label.chars().count() > MAX_LABEL {
            return Err(Error::Bad("label"));
        }
        let code = fresh_code()?;
        let (hash, now) = (digest(&code), (self.clock)());
        self.write(|c| {
            c.execute(
                "INSERT INTO releases_codes (hash, label, created_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![hash, label, now],
            )?;
            Ok(())
        })?;
        Ok(code)
    }

    /// Revoke every live code whose fingerprint is `fp`; returns how many.
    pub fn revoke_code(&self, fp: &str) -> Result<usize> {
        if fp.len() != 8 || !fp.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(Error::Bad("fingerprint"));
        }
        let now = (self.clock)();
        self.write(|c| {
            Ok(c.execute(
                "UPDATE releases_codes SET revoked_at = ?1
                 WHERE substr(hash, 1, 8) = ?2 AND revoked_at IS NULL",
                rusqlite::params![now, fp.to_ascii_lowercase()],
            )?)
        })
    }

    /// Every code, newest first, without its hash.
    pub fn codes(&self) -> Result<Vec<CodeView>> {
        let rows = self.read(|c| {
            Ok(c.all::<(String, String, i64, Option<i64>)>(
                "SELECT label, hash, created_at, revoked_at FROM releases_codes
                 ORDER BY created_at DESC, hash",
                [],
            )?)
        })?;
        Ok(rows
            .into_iter()
            .map(|(label, hash, created_at, rev)| CodeView {
                label,
                fingerprint: hash[..8].to_string(),
                created_at,
                revoked: rev.is_some(),
            })
            .collect())
    }

    /// A NEW grant for a live code, or `None` for an unknown or revoked one;
    /// [`Error::Saturated`] (and no row) once this hour's grant cap is spent.
    pub fn unlock(&self, code: &str) -> Result<Option<String>> {
        if code.is_empty() || code.len() > MAX_CODE {
            return Ok(None);
        }
        let (hash, now) = (digest(code), (self.clock)());
        let grant: String = random(24)?.iter().map(|b| format!("{b:02x}")).collect();
        let gh = digest(&grant);
        self.write(|c| {
            let live = "SELECT hash FROM releases_codes WHERE hash = ?1 AND revoked_at IS NULL";
            if c.opt::<(String,)>(live, [&hash])?.is_none() {
                return Ok(None);
            }
            self.gate.mint(now)?;
            c.execute(
                "INSERT INTO releases_grants (hash, code_hash, expires_at) VALUES (?1, ?2, ?3)",
                rusqlite::params![gh, hash, now + GRANT_MS],
            )?;
            Ok(Some(grant))
        })
    }

    /// True while `grant` is unexpired and its code is still live (checked every call).
    pub fn grant_ok(&self, grant: &str) -> Result<bool> {
        if grant.len() != 48 || !grant.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(false);
        }
        let (gh, now) = (digest(grant), (self.clock)());
        self.read(|c| {
            Ok(c.opt::<(i64,)>(
                "SELECT 1 FROM releases_grants g JOIN releases_codes k ON k.hash = g.code_hash
                 WHERE g.hash = ?1 AND g.expires_at > ?2 AND k.revoked_at IS NULL",
                rusqlite::params![gh, now],
            )?
            .is_some())
        })
    }
}
