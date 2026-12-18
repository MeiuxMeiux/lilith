//! The `text_fx` block (W4-08b): editors pick a `ui/kit/textfx` effect for a heading.
//! It lowers to the skin's `TextFx`, which keeps the real text in an `<hN>` inside
//! `<li-textfx>`. An unknown or over-long effect chain, or over-long text, lowers to a
//! plain heading: the words always render, only the animation is dropped.

use serde::{Deserialize, Serialize};

use super::SkinBlock as S;

/// Heading level when the block names none.
pub const DEFAULT_LEVEL: u8 = 2;

/// Stored shape: `{"kind":"text_fx","text":..,"effect":"type+dust","seed":7,"level":2}`.
/// `seed` must be a non-negative integer (u32) or the block does not parse.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextFx {
    pub text: String,
    pub effect: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<u8>,
}

impl TextFx {
    /// The heading level to render, clamped to 1..=6.
    pub fn level(&self) -> u8 {
        self.level.unwrap_or(DEFAULT_LEVEL).clamp(1, 6)
    }
}

/// Lower to the skin: a validated `TextFx`, or a plain `Heading` with the same text.
pub(super) fn lower(b: TextFx) -> S {
    let level = b.level();
    let effect = S::textfx_effect(&b.effect).filter(|_| S::textfx_text_ok(&b.text));
    match effect {
        Some(effect) => S::TextFx {
            text: b.text,
            effect,
            seed: b.seed,
            level,
        },
        None => S::Heading {
            level,
            text: b.text,
        },
    }
}
