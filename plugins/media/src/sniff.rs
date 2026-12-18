//! Type an upload by its content only (never a name, extension or client MIME), then
//! cap its size per kind. Raster images, SVG, audio and PDF are accepted.

use crate::{Error, Result};
use lilith_media::audio::{sniff_audio, AudioKind};
use lilith_media::Limits;

/// What an upload is, by content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sniffed {
    Raster(lilith_media::Kind),
    Svg,
    Audio(AudioKind),
    Pdf,
}

/// Per-kind byte caps. [`Caps::default`] is the upload policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    pub image: Limits,
    pub svg: usize,
    pub audio: usize,
    pub file: usize,
}

impl Default for Caps {
    fn default() -> Self {
        Self {
            image: Limits::default(),
            svg: 1024 * 1024,
            audio: 200 * 1024 * 1024,
            file: 20 * 1024 * 1024,
        }
    }
}

fn is_svg(b: &[u8]) -> bool {
    let head = &b[..b.len().min(1024)];
    let t = String::from_utf8_lossy(head).to_ascii_lowercase();
    let t = t.trim_start_matches('\u{feff}').trim_start();
    (t.starts_with("<svg") || t.starts_with("<?xml")) && t.contains("<svg")
}

/// Classify `b` and check its kind's cap. Empty or unrecognised = [`Error::Unknown`].
pub fn sniff(b: &[u8], caps: &Caps) -> Result<Sniffed> {
    if b.is_empty() {
        return Err(Error::Unknown);
    }
    let got = b.len();
    let cap = |cap: usize, k: Sniffed| {
        if got > cap {
            Err(Error::TooLarge { got, cap })
        } else {
            Ok(k)
        }
    };
    let mut probe = caps.image;
    probe.max_bytes = usize::MAX;
    if let Ok(k) = lilith_media::sniff(b, &probe) {
        return cap(caps.image.max_bytes, Sniffed::Raster(k));
    }
    if b.starts_with(b"%PDF-") {
        return cap(caps.file, Sniffed::Pdf);
    }
    if is_svg(b) {
        return cap(caps.svg, Sniffed::Svg);
    }
    match sniff_audio(b) {
        Ok(k) => cap(caps.audio, Sniffed::Audio(k)),
        Err(_) => Err(Error::Unknown),
    }
}

/// File extension for a stored object of this MIME.
pub fn ext(mime: &str) -> &'static str {
    match mime {
        "image/jpeg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "image/gif" => "gif",
        "image/svg+xml" => "svg",
        "application/pdf" => "pdf",
        "audio/mpeg" => "mp3",
        "audio/flac" => "flac",
        "audio/wav" | "audio/x-wav" => "wav",
        "audio/ogg" => "ogg",
        "audio/mp4" => "m4a",
        "audio/aiff" | "audio/x-aiff" => "aiff",
        _ => "bin",
    }
}
