//! Hecate: the ways in (card LILITH-W3-02).
//!
//! - A **way in** is something that signs a person in on its own: a live passkey, or the
//!   optional passphrase. Recovery codes are **not** a way in: a recovery code only lets
//!   the caller add a passkey (A2-05 `use_recovery` returns the user and never a session).
//! - [`ways_in`] counts them; [`WaysIn::health`] scores the account 0-100 for the account
//!   screen (two passkeys, a recovery set and the passphrase = 100; one passkey alone = 40).
//! - The passphrase (feature `passphrase`, ON by default) is argon2id-hashed,
//!   set and removed only with a fresh step-up, locked after [`Policy::max_fails`] wrong
//!   tries for [`Policy::lock_ms`] (doubled per repeat lock until a match), and records
//!   `established_by` (the session that set it).
//!   [`Policy::passphrase`] is the owner's runtime switch (default on): off refuses every
//!   set and sign-in without deleting anything. Built without the feature, none of the
//!   passphrase code is in the binary and [`migrations`] is empty.
//! - Last way in: removing the passphrase is refused while the user has no live passkey
//!   ([`Error::LastWayIn`]); A2-03 already refuses removing the last passkey.

mod error;
#[cfg(feature = "passphrase")]
mod passphrase;
#[cfg(feature = "passphrase")]
mod schema;
#[cfg(all(test, feature = "passphrase"))]
mod tests;
#[cfg(all(test, feature = "passphrase"))]
mod tests_lock;
#[cfg(all(test, feature = "passphrase"))]
mod tests_rig;
#[cfg(all(test, feature = "passphrase"))]
mod tests_ways;
mod ways;

pub use error::{Error, Result};
#[cfg(feature = "passphrase")]
pub use passphrase::Passphrases;
#[cfg(feature = "passphrase")]
pub use schema::PLUGIN;
pub use ways::{ways_in, WaysIn};

/// Owner-configurable passphrase rules. `Default` is the shipped default.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Policy {
    /// Allow the passphrase fallback at all (default true).
    pub passphrase: bool,
    /// Shortest passphrase in characters after NFKC (default 12).
    pub min_len: usize,
    /// Wrong tries in a row before a lock (default 5).
    pub max_fails: u32,
    /// First lock length in ms (default 15 minutes); each repeat lock doubles it.
    pub lock_ms: i64,
}

impl Default for Policy {
    fn default() -> Self {
        Self {
            passphrase: true,
            min_len: 12,
            max_fails: 5,
            lock_ms: 15 * 60 * 1000,
        }
    }
}

/// Longest passphrase accepted, in characters (keeps argon2 input bounded).
pub const MAX_LEN: usize = 1024;

/// The Hecate migrations (additive). Run after the setup migrations. Empty without the
/// `passphrase` feature.
pub fn migrations(
) -> std::result::Result<Vec<lilith_store::migrate::Migration>, lilith_store::migrate::Error> {
    #[cfg(feature = "passphrase")]
    return schema::migrations();
    #[cfg(not(feature = "passphrase"))]
    Ok(Vec::new())
}
