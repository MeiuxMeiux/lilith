//! Procedural backgrounds from the skin palette: a diagonal gradient, seeded value noise
//! and a four-corner mesh. Pure functions of (kind, size, palette, seed), so a palette
//! change re-derives every background locally, at no cost, with identical bytes on rerun.

use image::{DynamicImage, Rgb as Px, RgbImage};

use super::palette::{Palette, Rgb};
use super::recolor::{lut, mix};
use super::{check_size, finish, Result};

/// Noise lattice cell, in pixels.
const CELL: u32 = 64;

/// Which background to draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Background {
    /// Top-left `bg` through `surface` and `accent` to bottom-right.
    Gradient,
    /// Smooth value noise over `bg`, `surface`, `muted`; same seed, same field.
    Noise { seed: u64 },
    /// Corners `bg`, `surface`, `accent`, `muted`, blended bilinearly.
    Mesh,
}

impl Background {
    /// Every kind, noise at `seed`.
    pub fn all(seed: u64) -> [Self; 3] {
        [Self::Gradient, Self::Noise { seed }, Self::Mesh]
    }
}

/// SplitMix64 step: a fixed, portable hash for lattice values.
fn hash(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// Lattice value 0..=255 at cell (`cx`, `cy`).
fn lattice(seed: u64, cx: u32, cy: u32) -> u32 {
    let k = seed ^ (u64::from(cx) << 32 | u64::from(cy));
    u32::try_from(hash(k) & 0xff).unwrap_or(0)
}

/// Smoothstep weight on 0..=CELL scaled to 0..=256 (integer, so portable).
fn smooth(f: u32) -> u32 {
    let t = f * 256 / CELL;
    t * t * (768 - 2 * t) / 65_536
}

/// Bilinear blend of four 0..=255 values by 0..=256 weights.
fn bilerp(v: [u32; 4], wx: u32, wy: u32) -> u32 {
    let top = v[0] * (256 - wx) + v[1] * wx;
    let bot = v[2] * (256 - wx) + v[3] * wx;
    (top * (256 - wy) + bot * wy) / 65_536
}

fn pixel(kind: Background, p: &Palette, table: &[Rgb; 256], x: u32, y: u32, w: u32, h: u32) -> Rgb {
    let fx = if w > 1 { x * 256 / (w - 1) } else { 0 };
    let fy = if h > 1 { y * 256 / (h - 1) } else { 0 };
    match kind {
        Background::Gradient => table[((fx + fy) / 2).min(255) as usize],
        Background::Noise { seed } => {
            let (cx, cy) = (x / CELL, y / CELL);
            let v =
                [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(dx, dy)| lattice(seed, cx + dx, cy + dy));
            let n = bilerp(v, smooth(x % CELL), smooth(y % CELL));
            table[n.min(255) as usize]
        }
        Background::Mesh => {
            let top = mix(p.bg, p.surface, fx.min(255) as usize);
            let bot = mix(p.accent, p.muted, fx.min(255) as usize);
            mix(top, bot, fy.min(255) as usize)
        }
    }
}

/// Draw `kind` at `width` x `height` from `palette`.
pub fn render(
    kind: Background,
    width: u32,
    height: u32,
    palette: &Palette,
) -> Result<DynamicImage> {
    check_size(width, height)?;
    let table = match kind {
        Background::Noise { .. } => lut(&[palette.bg, palette.surface, palette.muted]),
        _ => lut(&[palette.bg, palette.surface, palette.accent]),
    };
    let img = RgbImage::from_fn(width, height, |x, y| {
        Px(pixel(kind, palette, &table, x, y, width, height))
    });
    Ok(DynamicImage::ImageRgb8(img))
}

/// Draw and re-encode one background as PNG.
pub fn background(kind: Background, width: u32, height: u32, palette: &Palette) -> Result<Vec<u8>> {
    finish(&render(kind, width, height, palette)?)
}

/// Re-derive every background kind for `palette` at one size (call on a skin change).
pub fn derive(
    palette: &Palette,
    width: u32,
    height: u32,
    seed: u64,
) -> Result<Vec<(Background, Vec<u8>)>> {
    Background::all(seed)
        .into_iter()
        .map(|k| Ok((k, background(k, width, height, palette)?)))
        .collect()
}
