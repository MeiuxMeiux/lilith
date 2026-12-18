//! Click-to-load embed facade (DS-05): our own tile and a real `<button>`, carrying only
//! the provider id and a typed media ref. No third-party URL, image or frame is in the
//! page; the `embed` island builds the player and swaps it in after the click.
use serde::{Deserialize, Serialize};

use super::url::esc;

/// A provider player behind a click (`provider` = registry id, `media` = typed ref).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facade {
    pub provider: String,
    pub media: String,
    #[serde(default)]
    pub title: String,
}

/// Provider ids are `[a-z]{1,24}`.
fn provider_ok(p: &str) -> bool {
    (1..=24).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_lowercase())
}

/// Media refs are 1..=200 of `[A-Za-z0-9_=/-]`, no empty segment.
fn media_ok(m: &str) -> bool {
    (1..=200).contains(&m.len())
        && m.split('/').all(|s| !s.is_empty())
        && m.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-=/".contains(&b))
}

impl Facade {
    /// Both parts are well formed (else the facade renders as its title only).
    pub fn ok(&self) -> bool {
        provider_ok(&self.provider) && media_ok(&self.media)
    }

    /// The facade markup; a malformed one is a plain paragraph with no island.
    pub fn html(&self) -> String {
        let title = if self.title.trim().is_empty() {
            "Play"
        } else {
            self.title.as_str()
        };
        if !self.ok() {
            return format!("<p class=\"li-embed\">{}</p>", esc(title));
        }
        format!(
            "<div class=\"li-embed li-facade\" data-island=\"embed\" data-provider=\"{p}\" \
             data-media=\"{m}\"><button type=\"button\" class=\"li-facade-play\" \
             aria-label=\"Play: {t}\"><span class=\"li-facade-art\" aria-hidden=\"true\"></span>\
             <span class=\"li-facade-title\">{t}</span></button></div>",
            p = self.provider,
            m = esc(&self.media),
            t = esc(title),
        )
    }
}
