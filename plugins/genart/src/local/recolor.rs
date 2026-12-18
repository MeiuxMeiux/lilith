//! Palette remap and duotone: each pixel's luma indexes a 256-entry table built from
//! colour stops, so the output uses only the skin's colours (and blends between them).
//! Alpha is kept as is.

use image::{DynamicImage, RgbaImage};

use super::palette::{luma, Palette, Rgb};
use super::{finish, load, Result};

/// Lookup table: luma 0..=255 to a colour, linear between evenly spaced `stops`.
/// No stops gives black; one stop gives that colour everywhere.
pub fn lut(stops: &[Rgb]) -> [Rgb; 256] {
    let mut out = [[0u8; 3]; 256];
    let Some(last) = stops.len().checked_sub(1) else {
        return out;
    };
    for (l, slot) in out.iter_mut().enumerate() {
        if last == 0 {
            *slot = stops[0];
            continue;
        }
        // Position on the ramp in 1/255 steps: l * last / 255, split into index + rest.
        let pos = l * last;
        let i = (pos / 255).min(last - 1);
        let rest = pos - i * 255;
        *slot = mix(stops[i], stops[i + 1], rest);
    }
    out
}

/// `a` + (`b` - `a`) * `t` / 255, per channel, rounded.
pub fn mix(a: Rgb, b: Rgb, t: usize) -> Rgb {
    let t = i32::try_from(t.min(255)).unwrap_or(255);
    let ch = |x: u8, y: u8| {
        let (x, y) = (i32::from(x), i32::from(y));
        u8::try_from(x + ((y - x) * t + 127 * (y - x).signum()) / 255).unwrap_or(u8::MAX)
    };
    [ch(a[0], b[0]), ch(a[1], b[1]), ch(a[2], b[2])]
}

/// Map every pixel of `img` through `table` by its luma.
pub fn apply(img: &DynamicImage, table: &[Rgb; 256]) -> DynamicImage {
    let mut px: RgbaImage = img.to_rgba8();
    for p in px.pixels_mut() {
        let [r, g, b, a] = p.0;
        let [r, g, b] = table[usize::from(luma([r, g, b]))];
        p.0 = [r, g, b, a];
    }
    DynamicImage::ImageRgba8(px)
}

/// Remap an image onto the full skin ramp (darkest to brightest).
pub fn remap_image(img: &DynamicImage, palette: &Palette) -> DynamicImage {
    apply(img, &lut(&palette.ramp()))
}

/// Two-colour version: shadows to `dark`, highlights to `light`.
pub fn duotone_image(img: &DynamicImage, dark: Rgb, light: Rgb) -> DynamicImage {
    apply(img, &lut(&[dark, light]))
}

/// Uploaded bytes in, remapped PNG out.
pub fn remap(bytes: &[u8], palette: &Palette) -> Result<Vec<u8>> {
    finish(&remap_image(&load(bytes)?, palette))
}

/// Uploaded bytes in, duotone PNG out (the palette's darkest and brightest ends).
pub fn duotone(bytes: &[u8], palette: &Palette) -> Result<Vec<u8>> {
    let (dark, light) = palette.duotone_pair();
    finish(&duotone_image(&load(bytes)?, dark, light))
}
