//! Orpheus: audio import. Typing by magic ([`AudioKind`]), a best-source plan per track
//! ([`plan`]), an ffmpeg wrapper that only builds argv and parses output ([`Ffmpeg`]),
//! and download gating by entitlement ([`gate`]).
//!
//! Nothing here touches the network. ffmpeg runs through a [`Runner`], so tests use a
//! fake and production uses [`SystemRunner`] (nice + `prlimit --core=1`, no shell).

mod ffmpeg;
mod gate;
mod kind;
mod loud;
mod plan;
mod runner;

pub use ffmpeg::Ffmpeg;
pub use gate::{gate, Download, Gated, Offer, Tier};
pub use kind::{sniff_audio, AudioKind, SNIFF_BYTES};
pub use loud::{parse_loudness, Loudness};
pub use plan::{candidate, plan, Candidate, Dup, Plan};
pub use runner::{Output, Runner, SystemRunner};

/// Typed audio failures.
#[derive(Debug, thiserror::Error)]
pub enum AudioError {
    #[error("empty audio file")]
    Empty,
    #[error("unknown or unsupported audio type (typed by magic bytes)")]
    Unknown,
    #[error("no audio sources to import")]
    NoSources,
    #[error("bad track key {0:?}")]
    BadKey(String),
    #[error("ffmpeg failed (exit {code:?}): {tail}")]
    Ffmpeg { code: Option<i32>, tail: String },
    #[error("no loudness report in ffmpeg output")]
    NoLoudness,
    #[error("{tier:?} download needs entitlement {feature:?}")]
    NotEntitled { tier: Tier, feature: String },
    #[error("no {0:?} file for this track")]
    Missing(Tier),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

/// Result alias for audio import.
pub type AudioResult<T> = std::result::Result<T, AudioError>;
