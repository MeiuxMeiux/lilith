//! The `links` block (W6-07f): a titled list of links, lowered 1:1 to the skin's
//! `Links`. Caps are the skin's (`validate_links`): an over-cap block lowers to the
//! placeholder, never a silently truncated list. Hrefs are judged only by the skin URL
//! guard (render drops a refused item; Markdown skips it the same way).

use serde::{Deserialize, Serialize};

use lilith_skin::render::{safe_href, LinkItem as SkinLinkItem};

use super::{SkinBlock as S, PLACEHOLDER};

/// Stored shape: `{"kind":"links","title":"..","items":[{"label","href","note"?}]}`.
/// A missing label or href, or `items` not an array, does not parse (placeholder).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Links {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub items: Vec<LinksItem>,
}

/// One stored entry. An absent note stays absent on re-serialize (byte-stable export).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinksItem {
    pub label: String,
    pub href: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

impl Links {
    fn skin(self) -> S {
        S::Links {
            title: self.title,
            items: self
                .items
                .into_iter()
                .map(|i| SkinLinkItem {
                    label: i.label,
                    href: i.href,
                    note: i.note,
                })
                .collect(),
        }
    }

    /// Searchable words: title, labels and notes (never hrefs).
    pub fn words(&self) -> impl Iterator<Item = &str> {
        let items = self
            .items
            .iter()
            .flat_map(|i| std::iter::once(i.label.as_str()).chain(i.note.as_deref()));
        self.title.as_deref().into_iter().chain(items)
    }

    /// Markdown: optional `## title`, then one `- [label](href) — note` line per item
    /// whose href passes the skin guard. Over cap = the placeholder, like the HTML.
    pub fn markdown(self) -> String {
        if self.clone().skin().validate_links().is_err() {
            return PLACEHOLDER.into();
        }
        let mut lines = Vec::new();
        if let Some(t) = self.title.as_deref().filter(|t| !t.trim().is_empty()) {
            lines.push(format!("## {}", md_esc(t)));
            lines.push(String::new());
        }
        for it in &self.items {
            let Some(h) = safe_href(&it.href) else {
                continue;
            };
            let mut l = format!("- [{}]({})", md_esc(&it.label), md_href(&h));
            if let Some(n) = it.note.as_deref().filter(|n| !n.trim().is_empty()) {
                l.push_str(&format!(" — {}", md_esc(n)));
            }
            lines.push(l);
        }
        lines.join("\n").trim_end().to_string()
    }
}

/// Lower to the skin; a block over any skin cap becomes the placeholder.
pub(super) fn lower(b: Links) -> S {
    let s = b.skin();
    match s.validate_links() {
        Ok(()) => s,
        Err(_) => S::Paragraph {
            text: PLACEHOLDER.into(),
        },
    }
}

/// Backslash-escape Markdown punctuation; line breaks become spaces (one line per item).
pub fn md_esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' | '[' | ']' | '(' | ')' | '*' | '_' | '`' | '<' | '>' | '#' => {
                out.push('\\');
                out.push(c);
            }
            '\r' | '\n' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

/// Percent-encode the few bytes that would end a Markdown link target early.
fn md_href(h: &str) -> String {
    let mut out = String::with_capacity(h.len());
    for c in h.chars() {
        match c {
            ' ' => out.push_str("%20"),
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            '<' => out.push_str("%3C"),
            '>' => out.push_str("%3E"),
            _ => out.push(c),
        }
    }
    out
}
