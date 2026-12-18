//! lilith-media (Narcissus): the upload path for images, on top of lilith-storage.
//!
//! - [`sniff`] types bytes by magic only, never by name or extension, and caps size.
//! - [`decode`] sets decode limits (pixels, allocation) so a decompression bomb is refused,
//!   and applies EXIF orientation before the metadata is dropped.
//! - [`ingest`] re-encodes (no EXIF, no GPS, no text chunks survive), builds width
//!   variants that never upscale, a dominant colour and a tiny placeholder, checks the
//!   owner's byte quota, then stores content-addressed objects.
//!
//! - [`audio`] (Orpheus) types audio by magic, plans one best source per track, wraps
//!   ffmpeg (stream encode, loudness) behind a runner, and gates downloads by entitlement.
//!
//! The API hands back manifest keys ([`lilith_storage::ObjectKey`]) only: never a URL,
//! and never a bucket host. Serving goes through the database manifest (lilithd, later).

pub mod audio;
mod colour;
mod decode;
mod encode;
mod ingest;
mod prepare;
mod sniff;

pub use colour::{dominant_hex, placeholder, PLACEHOLDER_MAX};
pub use decode::{decode, Decoded};
pub use encode::{encode, has_real_alpha, plan_widths, variant_kind, VARIANT_WIDTHS};
pub use ingest::{ingest, ingest_decoded, Ingested, Quota, Stored, MEDIA_CLASS};
pub use prepare::{prepare, Prepared};
pub use sniff::{sniff, Kind};

/// Size and decode caps. [`Limits::default`] is the upload policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Largest upload accepted, in bytes.
    pub max_bytes: usize,
    /// Largest decoded image, in pixels (width * height).
    pub max_pixels: u64,
    /// Largest single allocation the decoder may make, in bytes.
    pub max_alloc: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_bytes: 20 * 1024 * 1024,
            max_pixels: 40_000_000,
            max_alloc: 256 * 1024 * 1024,
        }
    }
}

/// Typed media failures. Every refusal happens before anything is written.
#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error("empty upload")]
    Empty,
    #[error("upload is {got} bytes; the cap is {cap}")]
    TooLarge { got: usize, cap: usize },
    #[error("unknown or unsupported content type (typed by magic bytes)")]
    Unknown,
    #[error("image is {width}x{height}; the cap is {cap} pixels")]
    TooManyPixels { width: u32, height: u32, cap: u64 },
    #[error("decoder limit hit: {0}")]
    DecodeLimit(String),
    #[error("image did not decode: {0}")]
    Decode(String),
    #[error("re-encode failed: {0}")]
    Encode(String),
    #[error("owner over quota: {used} used + {need} needed > {limit} allowed")]
    OverQuota { used: u64, need: u64, limit: u64 },
    #[error("storage: {0}")]
    Storage(#[from] lilith_storage::StorageError),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, MediaError>;
