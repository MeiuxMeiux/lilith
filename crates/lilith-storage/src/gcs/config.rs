//! GCS bucket config. The XML API speaks the S3 dialect, so this renders to the shared
//! S3 engine's [`R2Config`] with the fixed GCS host and the interop region `auto`.

use lilith_egress::Capability;

use crate::r2::R2Config;
use crate::OpClass;

/// The only host GCS calls go to (XML API, path-style `/<bucket>/<key>`).
pub const GCS_HOST: &str = "storage.googleapis.com";

/// One GCS bucket, signed with an HMAC interoperability key (SigV4).
#[derive(Debug, Clone)]
pub struct GcsConfig {
    /// Bucket name; `[a-z0-9-]`, 3..=63 (stricter than GCS, matches the naming plan).
    pub bucket: String,
    /// Default `Cache-Control` for puts; `PutOptions` overrides per call.
    pub cache_control: Option<String>,
    /// Bodies at or above this size go XML multipart.
    pub multipart_threshold: usize,
    /// Part size for multipart uploads (>= [`crate::r2::MIN_PART`]).
    pub part_size: usize,
}

impl GcsConfig {
    /// Defaults: immutable year-long cache, 16 MiB threshold, 8 MiB parts.
    pub fn new(bucket: &str) -> Self {
        Self {
            bucket: bucket.to_string(),
            cache_control: Some("public, max-age=31536000, immutable".into()),
            multipart_threshold: 16 * 1024 * 1024,
            part_size: 8 * 1024 * 1024,
        }
    }

    /// The S3-engine config: GCS host, region `auto`, same sizes and cache default.
    pub fn engine(&self) -> R2Config {
        let mut c = R2Config::new(GCS_HOST, &self.bucket);
        c.cache_control.clone_from(&self.cache_control);
        (c.multipart_threshold, c.part_size) = (self.multipart_threshold, self.part_size);
        c
    }

    /// Capability name for a billing class: `storage.<bucket>.a` / `.b`.
    pub fn capability_name(&self, class: OpClass) -> String {
        self.engine().capability_name(class)
    }

    /// The two capabilities to register: GCS host only, paid (1 cent reserved per
    /// call), reads capped at `max_get_bytes`.
    pub fn capabilities(&self, max_get_bytes: u64) -> [Capability; 2] {
        self.engine().capabilities(max_get_bytes)
    }
}
