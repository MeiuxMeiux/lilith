//! Skin palette: the colour tokens local ops draw from, `#rrggbb` only.

use std::collections::BTreeMap;

/// One colour, 8 bits per channel.
pub type Rgb = [u8; 3];

/// Colour tokens read from a skin, in this order; a missing or malformed one keeps the
/// default (the same dark defaults the echo OG card uses).
pub const KEYS: [&str; 5] = ["bg", "surface", "muted", "accent", "text"];
const DEFAULTS: [Rgb; 5] = [
    [0x14, 0x12, 0x1a],
    [0x1e, 0x1b, 0x26],
    [0xa9, 0xa2, 0xb8],
    [0xb4, 0x8c, 0xff],
    [0xf2, 0xee, 0xf8],
];

/// The five slots, by name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
    pub bg: Rgb,
    pub surface: Rgb,
    pub muted: Rgb,
    pub accent: Rgb,
    pub text: Rgb,
}

impl Default for Palette {
    fn default() -> Self {
        let [bg, surface, muted, accent, text] = DEFAULTS;
        Self {
            bg,
            surface,
            muted,
            accent,
            text,
        }
    }
}

/// `#rrggbb` (case-insensitive) to bytes; anything else is `None`.
pub fn parse_hex(v: &str) -> Option<Rgb> {
    let h = v.trim().strip_prefix('#')?;
    if h.len() != 6 || !h.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let ch = |i: usize| u8::from_str_radix(&h[i..i + 2], 16).ok();
    Some([ch(0)?, ch(2)?, ch(4)?])
}

/// Bytes back to lowercase `#rrggbb`.
pub fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

/// Integer Rec. 601 luma, 0..=255.
pub fn luma(c: Rgb) -> u8 {
    let [r, g, b] = c.map(u32::from);
    u8::try_from((299 * r + 587 * g + 114 * b) / 1000).unwrap_or(u8::MAX)
}

impl Palette {
    /// From a skin's token map (`lilith-skin` tokens, keys without `--li-`).
    pub fn from_tokens(t: &BTreeMap<String, String>) -> Self {
        let mut c = DEFAULTS;
        for (slot, key) in c.iter_mut().zip(KEYS) {
            if let Some(v) = t.get(key).and_then(|v| parse_hex(v)) {
                *slot = v;
            }
        }
        let [bg, surface, muted, accent, text] = c;
        Self {
            bg,
            surface,
            muted,
            accent,
            text,
        }
    }

    /// All five colours, darkest first (ties broken by value, so the order is stable).
    pub fn ramp(&self) -> Vec<Rgb> {
        let mut v = vec![self.bg, self.surface, self.muted, self.accent, self.text];
        v.sort_by_key(|c| (luma(*c), *c));
        v
    }

    /// The two duotone ends: darkest and brightest of the ramp.
    pub fn duotone_pair(&self) -> (Rgb, Rgb) {
        let r = self.ramp();
        (r[0], r[r.len() - 1])
    }
}
