//! lilith-storage: object storage behind one trait; the database manifest is the truth.
//!
//! [`ObjectStore`] has put/get/head/delete-by-key/sign-url and deliberately **no list**:
//! request paths must never enumerate a bucket. This does not compile:
//!
//! ```compile_fail
//! fn enumerate<S: lilith_storage::ObjectStore>(s: &S) {
//!     let _ = s.list();
//! }
//! ```
//!
//! Content-addressed writes go through [`ObjectStore::put_content`]: identical bytes
//! give one object, and a repeat costs one head (class B), never a put (class A).

pub mod gcs;
pub mod key;
pub mod lifecycle;
pub mod local;
pub mod manifest;
pub mod naming;
pub mod ops;
pub mod r2;
#[cfg(test)]
mod tests;

pub use gcs::{GcsConfig, GcsStore};
pub use key::{sha256_hex, ObjectKey};
pub use local::LocalStore;
pub use ops::{Op, OpClass, OpCounter, OpCounts};
pub use r2::{R2Config, R2Store};

/// Typed storage failures.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    #[error("invalid object key {key:?}: {why}")]
    InvalidKey { key: String, why: &'static str },
    #[error("object key {0:?} resolves outside the storage root (symlink)")]
    Escape(String),
    #[error("object {0:?} not found")]
    NotFound(String),
    #[error("storage root is not a usable directory: {0}")]
    BadRoot(String),
    #[error("signed url expired")]
    Expired,
    #[error("signed url signature mismatch")]
    BadSignature,
    #[error("signing key must be at least 32 bytes")]
    WeakSigningKey,
    #[error("storage credentials rejected ({code}): {fix}")]
    Credentials { code: String, fix: &'static str },
    #[error("storage provider error {status} {code}")]
    Remote { status: u16, code: String },
    #[error("storage request refused by egress: {0}")]
    Refused(String),
    #[error("storage transport: {0}")]
    Transport(String),
    #[error("storage config: {0}")]
    BadConfig(&'static str),
    #[error(
        "blocking storage call inside an async runtime; use the async methods or spawn_blocking"
    )]
    Blocking,
    #[error("storage i/o: {0}")]
    Io(#[from] std::io::Error),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, StorageError>;

/// Metadata returned by `head`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObjectMeta {
    pub size: u64,
}

/// What a put did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PutOutcome {
    /// Bytes were written.
    Written,
    /// Content-addressed object already existed; nothing written.
    AlreadyPresent,
}

/// HMAC key for signed URLs, handed in by the caller (from the vault), never read
/// from disk or env by this crate. Debug is redacted; no Clone, no Display.
pub struct SigningKey(Vec<u8>);

impl SigningKey {
    /// Wrap caller-supplied key bytes (>= 32 bytes).
    pub fn new(bytes: Vec<u8>) -> Result<Self> {
        if bytes.len() < 32 {
            return Err(StorageError::WeakSigningKey);
        }
        Ok(Self(bytes))
    }

    pub(crate) fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl std::fmt::Debug for SigningKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SigningKey(<redacted>)")
    }
}

impl Drop for SigningKey {
    fn drop(&mut self) {
        self.0.iter_mut().for_each(|b| *b = 0);
    }
}

/// The object-store contract. No `list`, by design.
pub trait ObjectStore {
    /// Write `bytes` at `key` (atomic replace).
    fn put(&self, key: &ObjectKey, bytes: &[u8]) -> Result<PutOutcome>;
    /// Read the whole object.
    fn get(&self, key: &ObjectKey) -> Result<Vec<u8>>;
    /// Metadata, or `None` when absent.
    fn head(&self, key: &ObjectKey) -> Result<Option<ObjectMeta>>;
    /// Delete one object by key; `false` when it was already absent.
    fn delete(&self, key: &ObjectKey) -> Result<bool>;
    /// An expiring signed URL/path for `key`, valid until `now_unix + ttl_secs`.
    fn sign_url(
        &self,
        key: &ObjectKey,
        now_unix: u64,
        ttl_secs: u64,
        signing_key: &SigningKey,
    ) -> Result<String>;
    /// Operation counts so far.
    fn ops(&self) -> OpCounts;

    /// Content-addressed put under `class`: head first, write only when absent.
    fn put_content(&self, class: &str, bytes: &[u8]) -> Result<(ObjectKey, PutOutcome)> {
        let key = ObjectKey::content(class, bytes)?;
        if self.head(&key)?.is_some() {
            return Ok((key, PutOutcome::AlreadyPresent));
        }
        let out = self.put(&key, bytes)?;
        Ok((key, out))
    }
}
