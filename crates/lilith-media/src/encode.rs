//! Re-encode from decoded pixels only, so no source metadata can ride along: JPEG stays
//! JPEG (quality 82, JFIF only), PNG and GIF become PNG (first frame), WebP stays WebP
//! (lossless). Width variants of an opaque image are JPEG q82 (smaller; no C encoder);
//! only real alpha keeps the lossless family. image's encoders write no EXIF, XMP, ICC
//! or text unless asked; we never ask.

use crate::{Kind, MediaError, Result};
use image::codecs::{jpeg::JpegEncoder, png::PngEncoder, webp::WebPEncoder};
use image::{imageops::FilterType, DynamicImage, ImageEncoder};

/// Variant widths, smallest first.
pub const VARIANT_WIDTHS: [u32; 3] = [480, 960, 1600];

const JPEG_QUALITY: u8 = 82;

/// Output kind for a source kind (GIF re-encodes as PNG).
pub(crate) fn out_kind(kind: Kind) -> Kind {
    match kind {
        Kind::Gif => Kind::Png,
        k => k,
    }
}

/// Output kind for width variants: JPEG unless the image has a pixel with alpha < 255,
/// in which case the original's family (PNG / lossless WebP) keeps the transparency.
pub fn variant_kind(img: &DynamicImage, kind: Kind) -> Kind {
    if has_real_alpha(img) {
        out_kind(kind)
    } else {
        Kind::Jpeg
    }
}

/// True if any pixel is less than fully opaque (an alpha channel alone is not enough).
pub fn has_real_alpha(img: &DynamicImage) -> bool {
    match img {
        DynamicImage::ImageLumaA8(i) => i.pixels().any(|p| p[1] < u8::MAX),
        DynamicImage::ImageRgba8(i) => i.pixels().any(|p| p[3] < u8::MAX),
        DynamicImage::ImageLumaA16(i) => i.pixels().any(|p| p[1] < u16::MAX),
        DynamicImage::ImageRgba16(i) => i.pixels().any(|p| p[3] < u16::MAX),
        DynamicImage::ImageRgba32F(i) => i.pixels().any(|p| p[3] < 1.0),
        other => other.color().has_alpha(),
    }
}

/// Widths to build for a source `width` px wide: only those strictly smaller, so a
/// variant is never an upscale (or a duplicate of the original).
pub fn plan_widths(width: u32) -> Vec<u32> {
    VARIANT_WIDTHS.into_iter().filter(|w| *w < width).collect()
}

/// Encode `img` as `kind`'s output format. Pixels in, bytes out; nothing else copied.
pub fn encode(img: &DynamicImage, kind: Kind) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let (w, h) = (img.width(), img.height());
    let alpha = img.color().has_alpha();
    let err = |e: image::ImageError| MediaError::Encode(e.to_string());
    match out_kind(kind) {
        Kind::Jpeg => {
            let rgb = img.to_rgb8();
            JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY)
                .write_image(&rgb, w, h, image::ExtendedColorType::Rgb8)
                .map_err(err)?;
        }
        Kind::Webp if alpha => {
            let px = img.to_rgba8();
            WebPEncoder::new_lossless(&mut out)
                .write_image(&px, w, h, image::ExtendedColorType::Rgba8)
                .map_err(err)?;
        }
        Kind::Webp => {
            let px = img.to_rgb8();
            WebPEncoder::new_lossless(&mut out)
                .write_image(&px, w, h, image::ExtendedColorType::Rgb8)
                .map_err(err)?;
        }
        _ if alpha => {
            let px = img.to_rgba8();
            PngEncoder::new(&mut out)
                .write_image(&px, w, h, image::ExtendedColorType::Rgba8)
                .map_err(err)?;
        }
        _ => {
            let px = img.to_rgb8();
            PngEncoder::new(&mut out)
                .write_image(&px, w, h, image::ExtendedColorType::Rgb8)
                .map_err(err)?;
        }
    }
    Ok(out)
}

/// Resize to `width` keeping aspect ratio (never called with a width >= the source).
pub(crate) fn resize(img: &DynamicImage, width: u32) -> DynamicImage {
    let height = (u64::from(img.height()) * u64::from(width) / u64::from(img.width())).max(1);
    let height = u32::try_from(height).unwrap_or(u32::MAX);
    img.resize_exact(width, height, FilterType::Triangle)
}
