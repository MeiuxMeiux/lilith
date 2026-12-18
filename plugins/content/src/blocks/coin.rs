//! The `coin` block (DS-89): shows one coin's public face (label, short link, faces).
//! It stores only the coin `slug` and an optional title; it lowers to the skin's
//! [`CoinBlock`] with no face, and the host fills the face from the coin plugin's public
//! view at serve time. Nothing renders while unfilled (plugin off, unknown slug); a face
//! smuggled into stored data is never read. A bad slug or title becomes the placeholder.

use serde::{Deserialize, Serialize};

pub use lilith_skin::render::coin::{CoinBlock, CoinFace};

use super::{md_esc, SkinBlock as S, PLACEHOLDER};

/// Stored shape: which coin and an optional heading.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Coin {
    pub slug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// A coin slug as the coin plugin stores it: 1..=64 of `A-Z a-z 0-9 -`.
pub fn slug_ok(s: &str) -> bool {
    (1..=64).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

impl Coin {
    fn ok(&self) -> bool {
        slug_ok(&self.slug) && self.title.as_ref().is_none_or(|t| t.chars().count() <= 300)
    }

    /// Lower to a face-less skin block (the host fills it), or the placeholder.
    pub fn lower(self) -> S {
        match self.ok() {
            true => S::Coin(CoinBlock {
                slug: self.slug,
                title: self.title,
                coin: None,
            }),
            false => S::Paragraph {
                text: PLACEHOLDER.into(),
            },
        }
    }

    /// Search words: the title only (the coin itself is live data).
    pub fn words(&self) -> impl Iterator<Item = &str> {
        self.title.as_deref().into_iter()
    }

    /// Markdown: the title as a heading plus a note naming the coin.
    pub fn markdown(&self) -> String {
        if !self.ok() {
            return PLACEHOLDER.into();
        }
        let note = format!("_[coin: {}]_", self.slug);
        match self.title.as_deref().filter(|t| !t.trim().is_empty()) {
            Some(t) => format!("## {}\n\n{note}", md_esc(t)),
            None => note,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{render, RenderCfg, PLACEHOLDER};
    use serde_json::json;

    #[test]
    fn unfilled_coin_renders_nothing_and_ignores_a_stored_face() {
        let face = json!({"label": "Fake", "link": "https://evil.example/x"});
        let doc = [json!({"kind": "coin", "slug": "tour", "title": "Scan", "coin": face})];
        assert_eq!(render(&doc, &RenderCfg::default()), "");
    }

    #[test]
    fn bad_slug_is_the_placeholder() {
        for slug in ["", "a b", "x/../y", &"a".repeat(65)] {
            let doc = [json!({"kind": "coin", "slug": slug})];
            let h = render(&doc, &RenderCfg::default());
            assert!(
                h.contains(&PLACEHOLDER.replace(['[', ']'], "")),
                "{slug}: {h}"
            );
        }
    }
}
