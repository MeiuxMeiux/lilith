//! The OG card: inputs, the content hash that names it, and the 1200x630 SVG template.
//! Every text field is XML-escaped; colours come from skin tokens (`#rrggbb` only).

use std::collections::BTreeMap;

use sha2::{Digest, Sha256};

pub use crate::text::{esc, wrap};

/// Card size in pixels (the OG large-image ratio).
pub const W: u32 = 1200;
pub const H: u32 = 630;
/// Bumped when the template changes, so old hashes never name new bytes.
const TEMPLATE: &str = "echo-card-v1";

/// Card colours from the active skin's tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub bg: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
}

impl Default for Palette {
    fn default() -> Self {
        Self {
            bg: "#14121a".into(),
            text: "#f2eef8".into(),
            muted: "#a9a2b8".into(),
            accent: "#b48cff".into(),
        }
    }
}

fn hex(v: Option<&String>) -> Option<String> {
    let v = v?.trim();
    let ok = v.len() == 7 && v.starts_with('#') && v[1..].bytes().all(|b| b.is_ascii_hexdigit());
    ok.then(|| v.to_ascii_lowercase())
}

impl Palette {
    /// From a skin pack's token map (`bg`, `text`, `muted`, `accent`); a missing or
    /// non-`#rrggbb` token keeps the default for that slot.
    pub fn from_tokens(t: &BTreeMap<String, String>) -> Self {
        let d = Self::default();
        Self {
            bg: hex(t.get("bg")).unwrap_or(d.bg),
            text: hex(t.get("text")).unwrap_or(d.text),
            muted: hex(t.get("muted")).unwrap_or(d.muted),
            accent: hex(t.get("accent")).unwrap_or(d.accent),
        }
    }
}

/// What one card shows. `path` is the page it links back to (embed route).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardInput {
    pub title: String,
    pub site: String,
    pub byline: String,
    pub path: String,
    pub palette: Palette,
}

impl CardInput {
    /// The content hash: 32 hex chars of SHA-256 over every field, length-prefixed.
    pub fn key(&self) -> String {
        let p = &self.palette;
        let mut h = Sha256::new();
        for f in [
            TEMPLATE,
            &self.title,
            &self.site,
            &self.byline,
            &self.path,
            &p.bg,
            &p.text,
            &p.muted,
            &p.accent,
        ] {
            h.update((f.len() as u64).to_be_bytes());
            h.update(f.as_bytes());
        }
        h.finalize()[..16]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect()
    }

    /// The SVG template filled in (text escaped, title wrapped to three lines).
    pub fn svg(&self) -> String {
        let p = &self.palette;
        let mut title = String::new();
        for (i, line) in wrap(&self.title, 26, 3).iter().enumerate() {
            let y = 250 + i * 84;
            title.push_str(&format!("<tspan x=\"96\" y=\"{y}\">{}</tspan>", esc(line)));
        }
        let byline = wrap(&self.byline, 52, 1).concat();
        format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{W}\" height=\"{H}\" viewBox=\"0 0 {W} {H}\">\
             <rect width=\"{W}\" height=\"{H}\" fill=\"{bg}\"/>\
             <rect x=\"0\" y=\"0\" width=\"24\" height=\"{H}\" fill=\"{ac}\"/>\
             <text font-family=\"Atkinson Hyperlegible\" font-weight=\"700\" font-size=\"40\" \
             fill=\"{ac}\" x=\"96\" y=\"130\">{site}</text>\
             <text font-family=\"Atkinson Hyperlegible\" font-weight=\"700\" font-size=\"72\" \
             fill=\"{fg}\">{title}</text>\
             <text font-family=\"Atkinson Hyperlegible\" font-weight=\"400\" font-size=\"34\" \
             fill=\"{mu}\" x=\"96\" y=\"560\">{by}</text></svg>",
            bg = p.bg,
            ac = p.accent,
            fg = p.text,
            mu = p.muted,
            site = esc(&self.site),
            by = esc(&byline),
        )
    }
}
