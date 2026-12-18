//! Mix cards (DS-25): a list of mixes, each with our own cover (a same-site media
//! variant, or a typographic tile), title, length and genre chips, plus a real
//! `<button>` carrying only `{provider, media}` like the embed facade. Nothing third-party
//! is in the page; the `mixes` island loads one player at a time after a click, builds
//! the chip filter, and (with `bar`) moves the player into a persistent mini bar.
use serde::{Deserialize, Serialize};

use super::facade::Facade;
use super::url::esc;

#[path = "mixes_html.rs"]
mod html;

/// Most mixes in one list; most chips per mix; longest chip.
pub const MAX_MIXES: usize = 48;
pub const MAX_GENRES: usize = 8;
const MAX_GENRE: usize = 32;
const MAX_TITLE: usize = 200;

/// One mix. `cover` is a `/p/media/<id>/<variant>` path or nothing; `provider`+`media`
/// make a play button, else `href` (skin URL guard) is a plain link, else text only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mix {
    pub title: String,
    #[serde(default)]
    pub length: Option<String>,
    #[serde(default)]
    pub genres: Vec<String>,
    #[serde(default)]
    pub cover: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub media: Option<String>,
    #[serde(default)]
    pub href: Option<String>,
}

/// The mix list block; `bar` asks for the persistent mini player bar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MixList {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub bar: bool,
    pub items: Vec<Mix>,
}

/// `h:mm:ss`, `mm:ss` or `m:ss` (digits and colons only).
pub(super) fn length_ok(l: &str) -> bool {
    let parts: Vec<&str> = l.split(':').collect();
    (2..=3).contains(&parts.len())
        && parts.iter().enumerate().all(|(i, p)| {
            let w = if i == 0 { 1..=2 } else { 2..=2 };
            w.contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit())
        })
}

/// `/p/media/<id>/<variant>`: id `[A-Za-z0-9_-]{1,64}`, variant also allows one-dot names.
pub fn cover_ok(c: &str) -> bool {
    let Some(rest) = c.strip_prefix("/p/media/") else {
        return false;
    };
    let seg = |s: &str, dot: bool| {
        (1..=64).contains(&s.len())
            && !s.starts_with('.')
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || (dot && b == b'.'))
    };
    matches!(rest.split_once('/'), Some((id, v)) if seg(id, false) && seg(v, true) && !v.contains(".."))
}

/// A genre chip as its filter key: trimmed, lowercased.
pub fn genre_key(g: &str) -> String {
    g.trim().to_lowercase()
}

impl Mix {
    pub(super) fn facade(&self) -> Option<Facade> {
        let f = Facade {
            provider: self.provider.clone()?,
            media: self.media.clone()?,
            title: self.title.clone(),
        };
        f.ok().then_some(f)
    }
}

impl MixList {
    /// Within caps: 1..=MAX_MIXES mixes, non-empty short titles, few short chips.
    pub fn ok(&self) -> bool {
        let mix_ok = |m: &Mix| {
            !m.title.trim().is_empty()
                && m.title.chars().count() <= MAX_TITLE
                && m.genres.len() <= MAX_GENRES
                && m.genres
                    .iter()
                    .all(|g| !g.trim().is_empty() && g.chars().count() <= MAX_GENRE)
        };
        (1..=MAX_MIXES).contains(&self.items.len())
            && self.items.iter().all(mix_ok)
            && self
                .title
                .as_deref()
                .is_none_or(|t| t.chars().count() <= MAX_TITLE)
    }

    /// Any mix has a live play button (the island has work to do).
    pub fn live(&self) -> bool {
        self.ok() && self.items.iter().any(|m| m.facade().is_some())
    }

    /// The island will build a genre filter row (2+ distinct keys): `data-filter` lets the
    /// skin hold that row's space until it lands (no layout shift, DS-46b).
    pub fn filters(&self) -> bool {
        let mut keys: Vec<String> = self
            .items
            .iter()
            .flat_map(|m| m.genres.iter().map(|g| genre_key(g)))
            .collect();
        keys.sort();
        keys.dedup();
        self.live() && keys.len() > 1
    }

    /// The list markup; an over-cap list renders nothing but its title.
    pub fn html(&self) -> String {
        let h = self.title.as_deref().filter(|t| !t.trim().is_empty());
        let h = h.map_or_else(String::new, |t| format!("<h2>{}</h2>", esc(t)));
        if !self.ok() {
            return h;
        }
        let island = if self.live() {
            " data-island=\"mixes\""
        } else {
            ""
        };
        let bar = if self.bar { " data-bar" } else { "" };
        let bar = if self.filters() {
            format!("{bar} data-filter")
        } else {
            bar.to_string()
        };
        let items: String = self.items.iter().map(Mix::html).collect();
        format!("<section class=\"li-mixes\"{island}{bar}>{h}<ul class=\"li-mix-list\">{items}</ul></section>")
    }
}
