//! The `mix_list` block (DS-25): mix cards with our own covers, typed lengths, genre
//! chips and a click-to-load play button. Each mix `url` goes through the embed
//! provider registry: an enabled provider's share URL becomes `{provider, media}` (no
//! third-party URL in the page), anything else a plain link (skin URL guard). Covers are
//! media library paths only (`/p/media/<id>/<variant>`), never a provider CDN image.
//! `bar` asks for the persistent mini player bar; the page CSP then allows that
//! provider's widget script (lilithd `site/embeds.rs`). Over any skin cap = placeholder.

use serde::{Deserialize, Serialize};

use lilith_skin::render::{cover_ok, Mix as SkinMix, MixList as SkinMixList};

use super::{md_esc, RenderCfg, SkinBlock as S, PLACEHOLDER};

/// Providers whose widget API the mini bar drives: (provider id, script origin).
/// The `mixes` island loads `<origin>/player/api.js` only with the bar on.
pub const WIDGETS: &[(&str, &str)] = &[("soundcloud", "https://w.soundcloud.com")];

/// Stored shape: `{"kind":"mix_list","title"?,"bar"?,"mixes":[{"title","url",..}]}`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixList {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub bar: bool,
    pub mixes: Vec<MixItem>,
}

/// One stored mix; absent optional fields stay absent on re-serialize.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixItem {
    pub title: String,
    pub url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub genres: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cover: Option<String>,
}

impl MixList {
    fn skin(self, cfg: &RenderCfg) -> SkinMixList {
        let item = |m: MixItem| {
            let fac = super::facade(&m.url, cfg);
            SkinMix {
                title: m.title,
                length: m.length,
                genres: m.genres,
                cover: m.cover.filter(|c| cover_ok(c)),
                provider: fac.as_ref().map(|f| f.0.to_string()),
                media: fac.map(|f| f.1),
                href: Some(m.url),
            }
        };
        SkinMixList {
            title: self.title,
            bar: self.bar,
            items: self.mixes.into_iter().map(item).collect(),
        }
    }

    /// This list asks for the bar and has a live play button for an enabled provider.
    pub fn wants_bar(&self, cfg: &RenderCfg) -> bool {
        self.bar && self.clone().skin(cfg).live()
    }

    /// Searchable words: title, mix titles and genres (never URLs).
    pub fn words(&self) -> impl Iterator<Item = &str> {
        let items = self.mixes.iter().flat_map(|m| {
            std::iter::once(m.title.as_str()).chain(m.genres.iter().map(String::as_str))
        });
        self.title.as_deref().into_iter().chain(items)
    }

    /// Markdown: optional `## title`, then `- title (length) — genres` per mix.
    pub fn markdown(self) -> String {
        if !self.clone().skin(&RenderCfg::default()).ok() {
            return PLACEHOLDER.into();
        }
        let mut lines = Vec::new();
        if let Some(t) = self.title.as_deref().filter(|t| !t.trim().is_empty()) {
            lines.extend([format!("## {}", md_esc(t)), String::new()]);
        }
        for m in &self.mixes {
            let mut l = format!("- {}", md_esc(&m.title));
            if let Some(len) = &m.length {
                l.push_str(&format!(" ({})", md_esc(len)));
            }
            if !m.genres.is_empty() {
                l.push_str(&format!(" — {}", md_esc(&m.genres.join(", "))));
            }
            lines.push(l);
        }
        lines.join("\n")
    }
}

/// Lower to the skin; a list over any skin cap becomes the placeholder.
pub(super) fn lower(b: MixList, cfg: &RenderCfg) -> S {
    let s = b.skin(cfg);
    if s.ok() {
        S::Mixes(s)
    } else {
        S::Paragraph {
            text: PLACEHOLDER.into(),
        }
    }
}
