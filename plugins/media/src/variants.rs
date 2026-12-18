//! Cut an upload into stored objects, all in memory first. Rasters: the re-encoded
//! original (`orig.<ext>`, no EXIF) plus width variants 390/768/1440 that never upscale,
//! each as a fallback (JPEG, or PNG/WebP when the image has real alpha) and a WebP kept
//! only when smaller. SVG: sanitized. Audio and PDF: stored as typed (no metadata parse).

use image::imageops::FilterType;
use image::DynamicImage;
use lilith_media::{decode, encode, variant_kind, Kind};

use crate::sniff::{ext, Sniffed};
use crate::{svg, Caps, Result};

/// Variant widths, smallest first.
pub const WIDTHS: [u32; 3] = [390, 768, 1440];

/// One object to store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Blob {
    /// `orig.<ext>` or `<width>.<ext>`.
    pub name: String,
    pub mime: &'static str,
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,
}

/// Everything an upload becomes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cut {
    pub kind: &'static str,
    pub blobs: Vec<Blob>,
    pub colour: String,
    pub placeholder: Option<Vec<u8>>,
}

fn blob(prefix: &str, mime: &'static str, w: u32, h: u32, data: Vec<u8>) -> Blob {
    let name = format!("{prefix}.{}", ext(mime));
    Blob {
        name,
        mime,
        width: w,
        height: h,
        data,
    }
}

fn sized(img: &DynamicImage, kind: Kind, prefix: &str) -> Result<Vec<Blob>> {
    let (w, h) = (img.width(), img.height());
    let fallback = encode(img, kind)?;
    let mut out = vec![blob(prefix, kind_mime(kind), w, h, fallback)];
    if kind != Kind::Webp {
        let webp = encode(img, Kind::Webp)?;
        if webp.len() < out[0].data.len() {
            out.push(blob(prefix, "image/webp", w, h, webp));
        }
    }
    Ok(out)
}

fn kind_mime(k: Kind) -> &'static str {
    match k {
        Kind::Gif => "image/png", // GIF re-encodes as PNG (first frame)
        k => k.mime(),
    }
}

fn raster(bytes: &[u8], caps: &Caps) -> Result<Cut> {
    let d = decode(bytes, &caps.image)?;
    let (w0, h0) = (d.image.width(), d.image.height());
    let mut blobs = vec![blob(
        "orig",
        kind_mime(d.kind),
        w0,
        h0,
        encode(&d.image, d.kind)?,
    )];
    let vk = variant_kind(&d.image, d.kind);
    for w in WIDTHS.into_iter().filter(|w| *w < w0) {
        let h = ((u64::from(h0) * u64::from(w)) / u64::from(w0)).max(1) as u32;
        let v = d.image.resize_exact(w, h, FilterType::Lanczos3);
        blobs.extend(sized(&v, vk, &w.to_string())?);
    }
    Ok(Cut {
        kind: "image",
        blobs,
        colour: lilith_media::dominant_hex(&d.image),
        placeholder: Some(lilith_media::placeholder(&d.image)?),
    })
}

/// Cut `bytes` (already typed as `s`) into objects.
pub fn cut(bytes: &[u8], s: Sniffed, caps: &Caps) -> Result<Cut> {
    let plain = |kind, mime, data: Vec<u8>| Cut {
        kind,
        blobs: vec![blob("orig", mime, 0, 0, data)],
        colour: String::new(),
        placeholder: None,
    };
    Ok(match s {
        Sniffed::Raster(_) => raster(bytes, caps)?,
        Sniffed::Svg => plain("image", "image/svg+xml", svg::sanitize(bytes)?),
        Sniffed::Audio(k) => plain("audio", k.mime(), bytes.to_vec()),
        Sniffed::Pdf => plain("file", "application/pdf", bytes.to_vec()),
    })
}
