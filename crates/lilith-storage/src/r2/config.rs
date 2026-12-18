//! Bucket config: endpoint, region, cache default, multipart sizes, capabilities.

use lilith_egress::Capability;

use super::MIN_PART;
use crate::{OpClass, Result, StorageError};

/// One bucket on one S3-compatible endpoint.
#[derive(Debug, Clone)]
pub struct R2Config {
    /// Endpoint host, e.g. `<account>.r2.cloudflarestorage.com` (path-style requests).
    pub host: String,
    pub bucket: String,
    /// SigV4 region (`auto` for R2).
    pub region: String,
    /// Default `Cache-Control` for puts; [`PutOptions`] overrides per call.
    pub cache_control: Option<String>,
    /// Bodies at or above this size go multipart.
    pub multipart_threshold: usize,
    /// Part size for multipart uploads (>= [`MIN_PART`]).
    pub part_size: usize,
}

impl R2Config {
    /// Defaults: region `auto`, immutable year-long cache, 16 MiB threshold, 8 MiB parts.
    pub fn new(host: &str, bucket: &str) -> Self {
        Self {
            host: host.to_ascii_lowercase(),
            bucket: bucket.to_string(),
            region: "auto".into(),
            cache_control: Some("public, max-age=31536000, immutable".into()),
            multipart_threshold: 16 * 1024 * 1024,
            part_size: 8 * 1024 * 1024,
        }
    }

    /// Capability name for a billing class: `storage.<bucket>.a` / `.b`.
    pub fn capability_name(&self, class: OpClass) -> String {
        let c = if class == OpClass::A { "a" } else { "b" };
        format!("storage.{}.{c}", self.bucket)
    }

    /// The two capabilities to register: this host only, paid (1 cent reserved per
    /// call, the ledger's granularity), reads capped at `max_get_bytes`.
    pub fn capabilities(&self, max_get_bytes: u64) -> [Capability; 2] {
        let host = [self.host.as_str()];
        [
            Capability::new(&self.capability_name(OpClass::A), &host).paid(1),
            Capability::new(&self.capability_name(OpClass::B), &host)
                .paid(1)
                .max_bytes(max_get_bytes),
        ]
    }

    pub(super) fn validate(&self) -> Result<()> {
        let b = self.bucket.as_bytes();
        let bucket_ok = (3..=63).contains(&b.len())
            && b.iter()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == b'-');
        if !bucket_ok {
            return Err(StorageError::BadConfig(
                "bucket must be 3..=63 of [a-z0-9-]",
            ));
        }
        if self.host.is_empty()
            || !self
                .host
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c))
        {
            return Err(StorageError::BadConfig("host must be a bare DNS name"));
        }
        if self.part_size < MIN_PART || self.multipart_threshold < self.part_size {
            return Err(StorageError::BadConfig(
                "part_size >= 5 MiB and threshold >= part_size",
            ));
        }
        Ok(())
    }
}
