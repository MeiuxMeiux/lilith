//! Bounded decode: the header is read first, the pixel cap is checked, then the full
//! decode runs under image's allocation limits. EXIF orientation is applied here so the
//! re-encoded output (which carries no EXIF) still shows the right way up.

use crate::{sniff, Kind, Limits, MediaError, Result};
use image::{DynamicImage, ImageDecoder, ImageError, ImageReader};
use std::io::Cursor;

/// A decoded upload: its sniffed kind and upright pixels.
#[derive(Debug, Clone)]
pub struct Decoded {
    pub kind: Kind,
    pub image: DynamicImage,
}

fn reader<'a>(bytes: &'a [u8], kind: Kind, limits: &Limits) -> ImageReader<Cursor<&'a [u8]>> {
    let mut r = ImageReader::new(Cursor::new(bytes));
    r.set_format(kind.format());
    let mut l = image::Limits::default();
    // No single side may exceed the whole pixel budget; the product is checked below.
    let side = u32::try_from(limits.max_pixels).unwrap_or(u32::MAX);
    l.max_image_width = Some(side);
    l.max_image_height = Some(side);
    l.max_alloc = Some(limits.max_alloc);
    r.limits(l);
    r
}

fn map(e: ImageError) -> MediaError {
    match e {
        ImageError::Limits(l) => MediaError::DecodeLimit(l.to_string()),
        other => MediaError::Decode(other.to_string()),
    }
}

/// Sniff, then decode under `limits`. A header claiming more than `max_pixels` is
/// refused before any pixel buffer is allocated.
pub fn decode(bytes: &[u8], limits: &Limits) -> Result<Decoded> {
    let kind = sniff(bytes, limits)?;
    let (width, height) = reader(bytes, kind, limits).into_dimensions().map_err(map)?;
    if u64::from(width) * u64::from(height) > limits.max_pixels {
        return Err(MediaError::TooManyPixels {
            width,
            height,
            cap: limits.max_pixels,
        });
    }
    let mut dec = reader(bytes, kind, limits).into_decoder().map_err(map)?;
    // Our own allocation guard; image's limit support differs per codec.
    if dec.total_bytes() > limits.max_alloc {
        return Err(MediaError::DecodeLimit(format!(
            "pixel buffer needs {} bytes; the cap is {}",
            dec.total_bytes(),
            limits.max_alloc
        )));
    }
    let orientation = dec.orientation().map_err(map)?;
    let mut image = DynamicImage::from_decoder(dec).map_err(map)?;
    image.apply_orientation(orientation);
    Ok(Decoded { kind, image })
}
