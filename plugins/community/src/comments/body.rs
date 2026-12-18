//! Comment bodies: a RichText subset (text spans with marks; links through the skin's
//! `safe_href`, no images, no embeds, no raw HTML). Stored as span JSON, rendered only
//! by the skin block model, so text is escaped by construction.

use std::collections::BTreeSet;

use lilith_skin::render::{safe_href, Block, Mark, Span};
use serde_json::Value;

use super::{Error, ResolveHandle, Result};

/// Most spans in one body.
pub const MAX_SPANS: usize = 200;
/// Most characters of text in one body.
pub const MAX_CHARS: usize = 10_000;
/// Most distinct mentions resolved per body.
const MAX_MENTIONS: usize = 20;
/// What a deleted comment renders as.
pub const TOMBSTONE: &str = "[deleted]";

/// A checked body: spans with unsafe links already reduced to plain text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Body(pub Vec<Span>);

impl Body {
    /// Parse span JSON (`[{"text": "...", "marks": [...]}]`), size-capped. A link whose
    /// href fails the skin URL guard loses its link mark (the text stays, escaped).
    pub fn parse(v: &Value) -> Result<Self> {
        let spans: Vec<Span> =
            serde_json::from_value(v.clone()).map_err(|_| Error::Bad("body is not spans"))?;
        if spans.is_empty() || spans.len() > MAX_SPANS {
            return Err(Error::Bad("body span count"));
        }
        let chars: usize = spans.iter().map(|s| s.text.chars().count()).sum();
        if chars == 0 || chars > MAX_CHARS {
            return Err(Error::Bad("body length"));
        }
        let spans = spans.into_iter().map(clean).collect();
        Ok(Self(spans))
    }

    /// Stored form (span JSON).
    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.0).unwrap_or_else(|_| "[]".into())
    }

    /// Load a stored body; anything malformed renders as the tombstone text.
    pub fn from_json(s: &str) -> Self {
        let spans = serde_json::from_str::<Vec<Span>>(s)
            .ok()
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| vec![plain(TOMBSTONE)]);
        Self(spans.into_iter().map(clean).collect())
    }

    /// Escaped HTML through the skin renderer.
    pub fn html(&self) -> String {
        Block::RichText {
            spans: self.0.clone(),
        }
        .html()
    }

    /// Member ids for each `@handle` in plain (non-code) text, resolved by the host.
    pub fn mentions(&self, resolve: &ResolveHandle) -> Vec<String> {
        let mut ids = BTreeSet::new();
        let handles = self
            .0
            .iter()
            .filter(|s| !s.marks.contains(&Mark::Code))
            .flat_map(|s| handles(&s.text));
        for h in handles.take(MAX_MENTIONS * 4) {
            if ids.len() >= MAX_MENTIONS {
                break;
            }
            if let Some(id) = resolve(&h) {
                ids.insert(id);
            }
        }
        ids.into_iter().collect()
    }
}

fn plain(t: &str) -> Span {
    Span {
        text: t.into(),
        marks: Vec::new(),
    }
}

/// Keep marks the skin knows; a link survives only with a guard-approved href.
fn clean(mut s: Span) -> Span {
    s.marks.retain_mut(|m| match m {
        Mark::Link { href } => match safe_href(href) {
            Some(ok) => {
                *href = ok;
                true
            }
            None => false,
        },
        _ => true,
    });
    s
}

fn handle_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'.' || b == b'-'
}

/// `@name` tokens (1..=32 handle bytes) not preceded by a handle byte (so no emails).
pub(crate) fn handles(t: &str) -> Vec<String> {
    let b = t.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'@' && (i == 0 || !handle_byte(b[i - 1])) {
            let end = (i + 1..b.len())
                .find(|&j| !handle_byte(b[j]))
                .unwrap_or(b.len());
            let name = t[i + 1..end].trim_end_matches(['.', '-']);
            if (1..=32).contains(&name.len()) {
                out.push(name.to_string());
            }
            i = end.max(i + 1);
        } else {
            i += 1;
        }
    }
    out
}
