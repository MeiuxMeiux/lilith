//! lilith-vault: encrypted, write-only secrets (card V2-06).
//!
//! - Each secret is sealed with XChaCha20-Poly1305 under a data key: a fresh random
//!   24-byte nonce per write, AAD = secret id + data key version.
//! - Data keys are versioned, each wrapped by the master key ([`MasterKey`]): a 0600
//!   file `vault.master` created once in the data dir (`create_new`, never overwritten).
//! - A wrong master key fails closed ([`VaultError::WrongMasterKey`]); a tampered row is
//!   [`VaultError::Tampered`]. Neither ever yields bytes.
//! - [`Vault::rotate`] appends a key version; [`Vault::rewrap`] re-encrypts older rows in
//!   place. Rows and key versions are never deleted (triggers enforce it).
//! - [`api`] (V2-07): write-only axum routes (set, replace, clear, test) behind step-up.
//! - Readable metadata is [`SecretMeta`]: fingerprint + last four. No public API returns
//!   plaintext except two narrow uses: a derived SigV4 key and [`HeaderSecret`] (one
//!   zeroized header value, only via a [`Grant`]: [`Vault::header_for`]); a secret keyed
//!   MAC is [`Vault::hmac_sha256_with`] or [`Vault::hmac_sha1_with`] (tag only). Secret
//!   types have no Display or Serialize, `Debug` prints a redaction, and decrypted
//!   buffers are zeroized on drop.
//!
//! ```compile_fail
//! # fn f(v: &lilith_vault::Vault, h: &lilith_vault::SecretHandle) {
//! v.use_secret(h, |b| b.to_vec()); // crate-private
//! # }
//! ```
//!
//! ```compile_fail
//! # fn f(v: &lilith_vault::Vault, h: &lilith_vault::SecretHandle) {
//! let _ = v.header_value(h); // SEC-V3: crate-private, use header_for + a Grant
//! # }
//! ```
//!
//! ```compile_fail
//! # fn f(v: &lilith_vault::Vault, h: &lilith_vault::SecretHandle) {
//! let _ = v.bearer_token(h); // SEC-V3: crate-private, use bearer_for + a Grant
//! # }
//! ```
//!
//! ```compile_fail
//! # fn f(h: &lilith_vault::SecretHandle) {
//! let _ = format!("{h}"); // no Display
//! # }
//! ```
//!
//! ```compile_fail
//! # fn f(k: lilith_vault::MasterKey) {
//! let _copy: lilith_vault::MasterKey = k.clone(); // no Clone: no copies of the key
//! # }
//! ```

pub mod api;
mod crypto;
mod keys;
mod master;
mod meta;
mod rotate;
mod schema;
mod seal_port;
mod sent;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_fail;
#[cfg(test)]
mod tests_keys;
#[cfg(test)]
mod tests_master;
#[cfg(test)]
mod tests_seal;
mod tx;
mod use_grant;
mod use_header;
mod use_sha1;
mod use_sigv4;
mod vault;

pub use master::{MasterKey, MASTER_FILE};
pub use meta::{SecretHandle, SecretMeta};
pub use schema::{install, migrations, PLUGIN};
pub use seal_port::MAX_SEALED;
pub use sent::SentTag;
pub use use_grant::Grant;
pub use use_header::HeaderSecret;
pub use use_sigv4::Sigv4Key;
pub use vault::{Vault, MAX_NAME, MAX_SECRET};

/// Why the vault refused or failed. Callers match on the variant; no message ever
/// carries secret bytes or a host path.
#[derive(Debug, thiserror::Error)]
pub enum VaultError {
    #[error("master key does not open the data key (wrong master key)")]
    WrongMasterKey,
    #[error("secret failed authentication (tampered or wrong key)")]
    Tampered,
    #[error("unknown data key version {0}")]
    UnknownKey(u32),
    #[error("master key file mode {0:o} is open to group or others (want 600)")]
    MasterPerms(u32),
    #[error("master key file {0:?}: {1}")]
    MasterFile(std::path::PathBuf, &'static str),
    #[error("no such secret")]
    NotFound,
    #[error("secret was sent to a client: it never rotates or clears (use a new name)")]
    SentToClient,
    #[error("invalid input: {0}")]
    Invalid(&'static str),
    #[error("os random source unavailable")]
    Random,
    #[error("encryption failed")]
    Crypto,
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
}

/// Vault result alias.
pub type Result<T> = std::result::Result<T, VaultError>;

/// Milliseconds since the Unix epoch.
pub(crate) fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}
