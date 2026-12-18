//! Crop to target sizes: scale to cover, then centre-crop, so the target is filled with
//! no letterbox. Output is re-encoded like an upload.

use image::{imageops::FilterType, DynamicImage};

use super::{check_size, finish, load, Result};

/// Target presets, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Open Graph large image, 1200x630.
    Og,
    /// Wide banner, 1500x500.
    Banner,
    /// Full-width hero, 1920x1080.
    Hero,
    /// App or favicon source, 512x512.
    Icon,
    /// Square social post, 1080x1080.
    Square,
    /// Any other size (checked against `MAX_SIDE`).
    Custom(u32, u32),
}

impl Target {
    /// Width and height.
    pub fn size(self) -> (u32, u32) {
        match self {
            Self::Og => (1200, 630),
            Self::Banner => (1500, 500),
            Self::Hero => (1920, 1080),
            Self::Icon => (512, 512),
            Self::Square => (1080, 1080),
            Self::Custom(w, h) => (w, h),
        }
    }
}

/// Scale `img` to cover `target` and centre-crop the overflow.
pub fn cover(img: &DynamicImage, target: Target) -> Result<DynamicImage> {
    let (w, h) = target.size();
    check_size(w, h)?;
    Ok(img.resize_to_fill(w, h, FilterType::Triangle))
}

/// Uploaded bytes in, cropped PNG out.
pub fn crop(bytes: &[u8], target: Target) -> Result<Vec<u8>> {
    finish(&cover(&load(bytes)?, target)?)
}
