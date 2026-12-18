//! Content typing by magic bytes. A name or extension is never consulted.

use crate::{Limits, MediaError, Result};

/// Image kinds this crate accepts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Jpeg,
    Png,
    Gif,
    Webp,
}

impl Kind {
    /// MIME type of the original kind.
    pub fn mime(self) -> &'static str {
        match self {
            Kind::Jpeg => "image/jpeg",
            Kind::Png => "image/png",
            Kind::Gif => "image/gif",
            Kind::Webp => "image/webp",
        }
    }

    pub(crate) fn format(self) -> image::ImageFormat {
        match self {
            Kind::Jpeg => image::ImageFormat::Jpeg,
            Kind::Png => image::ImageFormat::Png,
            Kind::Gif => image::ImageFormat::Gif,
            Kind::Webp => image::ImageFormat::WebP,
        }
    }
}

/// Type `bytes` by magic. Empty, over the size cap, or unrecognised = typed error.
pub fn sniff(bytes: &[u8], limits: &Limits) -> Result<Kind> {
    if bytes.is_empty() {
        return Err(MediaError::Empty);
    }
    if bytes.len() > limits.max_bytes {
        return Err(MediaError::TooLarge {
            got: bytes.len(),
            cap: limits.max_bytes,
        });
    }
    let b = bytes;
    if b.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Ok(Kind::Jpeg)
    } else if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok(Kind::Png)
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Ok(Kind::Gif)
    } else if b.len() >= 12 && &b[..4] == b"RIFF" && &b[8..12] == b"WEBP" {
        Ok(Kind::Webp)
    } else {
        Err(MediaError::Unknown)
    }
}
