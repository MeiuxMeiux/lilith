//! Ingest: decode, re-encode, build variants, check quota, then store. All encoding
//! happens in memory first, so a refusal (bad type, bomb, quota) writes nothing.
//! [`ingest_decoded`] takes an image already decoded (and checked) by the caller, so
//! one upload is decoded once.

use crate::{decode, prepare, Decoded, Kind, Limits};
use crate::{MediaError, Result};
use lilith_storage::{ObjectKey, ObjectStore};

/// Storage class for media objects: keys are `media/sha256/<2 hex>/<hex>`.
pub const MEDIA_CLASS: &str = "media";

/// One owner's byte quota, loaded by the caller (the database is the truth).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quota {
    /// Bytes this owner already holds.
    pub used: u64,
    /// Bytes this owner may hold.
    pub limit: u64,
}

/// One stored object: a manifest key, never a URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stored {
    pub key: ObjectKey,
    /// MIME of this object (variants may differ from the original).
    pub mime: &'static str,
    pub width: u32,
    pub height: u32,
    pub bytes: u64,
}

/// What ingest stored and computed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ingested {
    /// Kind sniffed from the upload.
    pub source: Kind,
    /// MIME of the stored original (each [`Stored`] carries its own).
    pub mime: &'static str,
    /// The re-encoded original.
    pub original: Stored,
    /// Width variants, smallest first; none wider than the original.
    pub variants: Vec<Stored>,
    /// Dominant colour, `#rrggbb`.
    pub colour: String,
    /// Tiny PNG placeholder bytes (inline in the record, not stored as an object).
    pub placeholder: Vec<u8>,
    /// Bytes charged to the owner's quota (original + variants).
    pub charged: u64,
}

/// Ingest `bytes` for an owner holding `quota`. Over quota = [`MediaError::OverQuota`]
/// and nothing is written.
pub fn ingest<S: ObjectStore>(
    store: &S,
    bytes: &[u8],
    quota: Quota,
    limits: &Limits,
) -> Result<Ingested> {
    ingest_decoded(store, &decode(bytes, limits)?, quota)
}

/// [`ingest`] for an upload the caller already ran through [`decode`]: [`prepare`],
/// the quota check, then [`Prepared::store`](crate::Prepared::store).
pub fn ingest_decoded<S: ObjectStore>(store: &S, d: &Decoded, quota: Quota) -> Result<Ingested> {
    let p = prepare(d)?;
    let need = p.need();
    if quota.used.saturating_add(need) > quota.limit {
        return Err(MediaError::OverQuota {
            used: quota.used,
            need,
            limit: quota.limit,
        });
    }
    p.store(store)
}
