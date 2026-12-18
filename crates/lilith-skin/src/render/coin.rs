//! Coin block (DS-89): a physical coin's public face on a site page. The content block
//! stores only the coin's `slug` and an optional title; the host fills [`CoinBlock::coin`]
//! from the coin plugin's public view before render. Unfilled (plugin off, unknown slug)
//! renders nothing at all. The face holds no key id, token or provider field, so none can
//! reach a page. Text escaped; faces are same-site images, the link passes the allowlist.
use serde::{Deserialize, Serialize};

use super::url::{esc, safe_href, safe_src};

/// Longest label or title shown.
const MAX_TEXT: usize = 300;

/// The public view of one coin, shaped by the host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CoinFace {
    pub label: String,
    /// The short link printed on the coin.
    pub link: String,
    /// Same-site media paths of the two faces.
    #[serde(default)]
    pub front: Option<String>,
    #[serde(default)]
    pub back: Option<String>,
}

/// The block: which coin, an optional heading, and the face the host filled in.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct CoinBlock {
    pub slug: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub coin: Option<CoinFace>,
}

fn short(t: &str) -> bool {
    t.chars().count() <= MAX_TEXT
}

fn img(src: Option<&str>, side: &str, label: &str) -> String {
    match src.and_then(safe_src) {
        Some(s) => format!(
            "<img class=\"li-coin-{side}\" src=\"{}\" alt=\"{} ({side})\" loading=\"lazy\">",
            esc(&s),
            esc(label)
        ),
        None => String::new(),
    }
}

impl CoinBlock {
    /// The section markup, or nothing when no face was filled in.
    pub fn html(&self) -> String {
        let Some(c) = self.coin.as_ref().filter(|c| short(&c.label)) else {
            return String::new();
        };
        let head = match self.title.as_deref() {
            Some(t) if short(t) && !t.trim().is_empty() => format!("<h2>{}</h2>", esc(t)),
            _ => String::new(),
        };
        let faces =
            img(c.front.as_deref(), "front", &c.label) + &img(c.back.as_deref(), "back", &c.label);
        let faces = match faces.is_empty() {
            true => faces,
            false => format!("<div class=\"li-coin-faces\">{faces}</div>"),
        };
        let link = match safe_href(&c.link) {
            Some(h) => {
                let shown = h.split_once("://").map_or(h.as_str(), |(_, r)| r);
                format!(
                    " <a class=\"li-coin-link\" href=\"{}\" rel=\"noopener\">{}</a>",
                    esc(&h),
                    esc(shown)
                )
            }
            None => String::new(),
        };
        format!(
            "<section class=\"li-coin\" data-reveal>{head}{faces}<p class=\"li-coin-label\">{}{link}</p></section>",
            esc(&c.label)
        )
    }
}
