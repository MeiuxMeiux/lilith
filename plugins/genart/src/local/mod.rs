//! G9-04 local recolor and derive: the free path. Every operation here is pure pixels in,
//! re-encoded bytes out. No `caps::Ctx`, no egress port, no ledger: nothing in this
//! module can make a network or paid call, so it works with no provider key and a $0 cap.
//!
//! - [`palette`]: skin tokens (`bg`, `surface`, `muted`, `accent`, `text`) as a ramp.
//! - [`recolor`]: palette remap and duotone through a 256-entry luma lookup table.
//! - [`background`]: gradient, value noise and four-corner mesh, seeded and procedural.
//! - [`crop`]: cover-crop to target presets (OG, banner, hero, icon, square).
//! - [`og`]: OG card from title + skin, text over a derived background.
//!
//! Inputs decode under the upload [`Limits`]; outputs go through [`finish`], which
//! re-encodes as PNG (no metadata) and refuses anything over the upload byte cap.
//! Same input + same skin = same bytes: integer and basic float math only, fixed seeds.

pub mod background;
pub mod crop;
pub mod og;
pub mod palette;
pub mod recolor;

pub use background::{derive, Background};
pub use crop::Target;
pub use palette::{Palette, Rgb};

use image::DynamicImage;
use lilith_media::{Kind, Limits, MediaError};

/// Longest side any local op will produce, in pixels.
pub const MAX_SIDE: u32 = 4096;

/// Why a local op refused. Nothing is stored on any refusal.
#[derive(Debug, thiserror::Error)]
pub enum LocalError {
    #[error("media: {0}")]
    Media(#[from] MediaError),
    #[error("size {width}x{height} is outside 1..={MAX_SIDE} per side")]
    Size { width: u32, height: u32 },
    #[error("output is {got} bytes; the upload cap is {cap}")]
    TooLarge { got: usize, cap: usize },
    #[error("render: {0}")]
    Render(String),
}

/// Result alias for local ops.
pub type Result<T> = std::result::Result<T, LocalError>;

/// Decode uploaded bytes under the upload policy (typed by magic, pixel and alloc caps).
pub fn load(bytes: &[u8]) -> Result<DynamicImage> {
    Ok(lilith_media::decode(bytes, &Limits::default())?.image)
}

/// Refuse a requested size of zero or over [`MAX_SIDE`].
pub fn check_size(width: u32, height: u32) -> Result<()> {
    let ok = |s: u32| (1..=MAX_SIDE).contains(&s);
    if ok(width) && ok(height) {
        Ok(())
    } else {
        Err(LocalError::Size { width, height })
    }
}

/// Re-encode as PNG from pixels only and enforce the upload byte cap.
pub fn finish(img: &DynamicImage) -> Result<Vec<u8>> {
    let out = lilith_media::encode(img, Kind::Png)?;
    let cap = Limits::default().max_bytes;
    if out.len() > cap {
        return Err(LocalError::TooLarge {
            got: out.len(),
            cap,
        });
    }
    Ok(out)
}
