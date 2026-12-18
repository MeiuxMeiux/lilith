//! Dominant colour and a tiny low-quality placeholder, both from decoded pixels.

use crate::{encode, Kind, Result};
use image::DynamicImage;

/// Longest side of the placeholder, in pixels.
pub const PLACEHOLDER_MAX: u32 = 16;

/// Dominant colour as `#rrggbb`: the most common 4-bit-per-channel bucket of a small
/// thumbnail (pixels under half alpha ignored), averaged over that bucket's pixels.
/// Ties go to the lowest bucket, so the answer is deterministic.
pub fn dominant_hex(img: &DynamicImage) -> String {
    let thumb = img.thumbnail(64, 64).to_rgba8();
    let mut count = vec![0u32; 4096];
    let mut sum = vec![[0u64; 3]; 4096];
    for p in thumb.pixels() {
        let [r, g, b, a] = p.0;
        if a < 128 {
            continue;
        }
        let i = (usize::from(r >> 4) << 8) | (usize::from(g >> 4) << 4) | usize::from(b >> 4);
        count[i] += 1;
        for (s, v) in sum[i].iter_mut().zip([r, g, b]) {
            *s += u64::from(v);
        }
    }
    let mut best = 0;
    for (i, c) in count.iter().enumerate() {
        if *c > count[best] {
            best = i;
        }
    }
    let n = u64::from(count[best].max(1));
    let [r, g, b] = sum[best].map(|s| u8::try_from(s / n).unwrap_or(u8::MAX));
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// A PNG at most [`PLACEHOLDER_MAX`] px on its longest side, small enough to inline.
pub fn placeholder(img: &DynamicImage) -> Result<Vec<u8>> {
    let tiny = img.thumbnail(PLACEHOLDER_MAX, PLACEHOLDER_MAX);
    encode(&tiny, Kind::Png)
}
