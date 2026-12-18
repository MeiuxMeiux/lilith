//! Typed backup failures. Display text lands in `backups_runs.error` and the job's
//! `last_error`, so it names what failed and never carries key material.

/// Everything a backup run can fail on.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("config: {0}")]
    Config(&'static str),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("snapshot: {0}")]
    Snapshot(#[from] rusqlite::Error),
    #[error("snapshot: the database stayed busy")]
    Busy,
    #[error("upload: {0}")]
    Storage(#[from] lilith_storage::StorageError),
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("encrypt: {0}")]
    Encrypt(String),
    #[error("decrypt: {0}")]
    Decrypt(String),
    /// Restore or drill refused or failed verification (target exists, manifest or
    /// checksum mismatch, integrity_check, row counts).
    #[error("restore: {0}")]
    Restore(String),
    /// Switching the live file: the caller is not an owner (checked live).
    #[error("switch: owner only")]
    NotOwner,
    /// Switching the live file needs a passkey step-up in the last 5 minutes.
    #[error("switch: fresh step-up required")]
    StepUpRequired,
    #[error("switch: auth: {0}")]
    Auth(String),
    /// The candidate file is not verified (or changed since the plan).
    #[error("switch: unverified: {0}")]
    Unverified(String),
    /// The switch is refused for another reason (path, pending switch, stale plan).
    #[error("switch: {0}")]
    Switch(String),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;
