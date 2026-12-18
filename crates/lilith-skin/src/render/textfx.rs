//! `TextFx` blocks: `<li-textfx data-island="textfx" effect seed><hN>text</hN></li-textfx>`. The real text stays
//! in the DOM (readers, search); the element only paints over it. The effect is checked
//! against the shipped `ui/kit/textfx` names; anything else renders a plain heading.
use super::block::Block;
use super::url::esc;

/// Effect names shipped in `ui/kit/textfx/effects.js` (6 effects + the `dust` modifier).
pub const TEXTFX_EFFECTS: &[&str] = &[
    "type", "scramble", "cascade", "wipe", "dissolve", "glitch", "dust",
];
/// Most effects in one `+` chain.
pub const TEXTFX_MAX_CHAIN: usize = 3;
/// Longest animated text in chars (the element's glyph cap); longer text renders plain.
pub const TEXTFX_MAX_TEXT: usize = 280;

impl Block {
    /// The normalized effect chain (`type+dust`), or `None` when any part is unknown,
    /// duplicated or empty, or the chain has more than [`TEXTFX_MAX_CHAIN`] parts.
    pub fn textfx_effect(effect: &str) -> Option<String> {
        let parts: Vec<String> = effect
            .split('+')
            .map(|p| p.trim().to_ascii_lowercase())
            .collect();
        let known = parts.iter().all(|p| TEXTFX_EFFECTS.contains(&p.as_str()));
        let unique = parts
            .iter()
            .enumerate()
            .all(|(i, p)| !parts[..i].contains(p));
        (parts.len() <= TEXTFX_MAX_CHAIN && known && unique).then(|| parts.join("+"))
    }

    /// Text short enough to animate (non-empty, at most [`TEXTFX_MAX_TEXT`] chars).
    pub fn textfx_text_ok(text: &str) -> bool {
        !text.trim().is_empty() && text.chars().count() <= TEXTFX_MAX_TEXT
    }

    /// A `TextFx` block that renders as `<li-textfx>` (valid effect and text), so the page
    /// needs the islands loader; anything else is a plain heading.
    pub fn textfx_live(&self) -> bool {
        matches!(self, Block::TextFx { text, effect, .. }
            if Self::textfx_text_ok(text) && Self::textfx_effect(effect).is_some())
    }

    /// HTML for a `TextFx` block; invalid effect or text falls back to a plain heading.
    pub(super) fn textfx_html(&self) -> String {
        let Block::TextFx {
            text,
            effect,
            seed,
            level,
        } = self
        else {
            return String::new();
        };
        let l = (*level).clamp(1, 6);
        let h = format!("<h{l}>{}</h{l}>", esc(text));
        match Self::textfx_effect(effect).filter(|_| Self::textfx_text_ok(text)) {
            Some(e) => {
                let s = seed.map(|s| format!(" seed=\"{s}\"")).unwrap_or_default();
                format!(
                    "<li-textfx data-island=\"textfx\" effect=\"{}\"{s}>{h}</li-textfx>",
                    esc(&e)
                )
            }
            None => h,
        }
    }
}
