//! The database is the truth about what a bucket holds (card S5-05).
//!
//! - [`schema`]: additive migrations (plugin id `storage`) for `storage_objects`
//!   (bucket, key, class, sha256, size, created) and the append-only reconcile log.
//! - [`Index`]: records objects and resolves key -> URL from the database only, so a
//!   page view never calls the bucket.
//! - [`Manifest`]: a per-bucket snapshot of the table, written to the bucket as one
//!   object; [`Debouncer`] coalesces bursts of changes into a single put.
//! - [`Index::reconcile`]: explicit, counted, at most once per 24 h per bucket unless an
//!   owner forces it (logged). It heads each recorded key, reports drift, never deletes.

mod debounce;
mod doc;
mod index;
mod reconcile;
pub mod schema;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_reconcile;

pub use debounce::Debouncer;
pub use doc::{Entry, Manifest};
pub use index::{Index, ObjectRecord};
pub use reconcile::{Drift, OwnerForce, Trigger, RECONCILE_INTERVAL_MS};

/// Manifest and reconcile failures.
#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("migration: {0}")]
    Migrate(#[from] lilith_store::migrate::Error),
    #[error("storage: {0}")]
    Storage(#[from] crate::StorageError),
    #[error("reconcile of {bucket:?} refused: last run at {last_ms}, next allowed at {next_ms}")]
    TooSoon {
        bucket: String,
        last_ms: i64,
        next_ms: i64,
    },
    #[error("bad manifest: {0}")]
    BadManifest(String),
    #[error("bad record: {0}")]
    BadRecord(String),
    #[error("no public base url for bucket {0:?}")]
    UnknownBucket(String),
}

/// Result alias for the manifest module.
pub type Result<T> = std::result::Result<T, ManifestError>;

/// Bucket names are one key segment (`[a-z0-9._-]`, no leading '.').
pub(crate) fn check_bucket(bucket: &str) -> Result<()> {
    if bucket.contains('/') || crate::ObjectKey::parse(bucket).is_err() {
        return Err(ManifestError::BadRecord(format!(
            "bad bucket name {bucket:?}"
        )));
    }
    Ok(())
}
