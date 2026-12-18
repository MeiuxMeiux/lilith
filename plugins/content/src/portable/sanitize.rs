//! Import-side block validation: the same model and decisions as the editor's lowering
//! ([`crate::blocks`]), applied to stored data. Unknown or malformed blocks (and columns
//! past the depth cap) become a placeholder rich-text block; an embed that is neither on the
//! allowlist with a typed id nor a known provider's share URL becomes a plain CTA link
//! (a provider URL stays an embed: request-time lowering makes it a facade when that
//! provider is enabled, a link otherwise, never a frame); unknown fields are dropped by
//! the typed parse. Text stays text: HTML only ever comes from the skin renderer.

use serde_json::{json, Value};

use crate::blocks::embed_providers::by_host;
use crate::blocks::{embed, embed_host, embed_id, ContentBlock as C, Embed, Link, RenderCfg};
use crate::blocks::{MAX_DEPTH, PLACEHOLDER};

/// The stored form of the placeholder block.
pub fn placeholder() -> Value {
    json!({"kind": "rich_text", "spans": [{"text": PLACEHOLDER, "marks": []}]})
}

/// Clean a document: every block re-serialized from the typed model.
pub fn clean(doc: &[Value], cfg: &RenderCfg) -> Vec<Value> {
    doc.iter().map(|v| one(v, cfg, 0)).collect()
}

fn one(v: &Value, cfg: &RenderCfg, depth: usize) -> Value {
    let Some(b) = C::parse(v) else {
        return placeholder();
    };
    let b = match b {
        C::Columns { columns } if depth < MAX_DEPTH => C::Columns {
            columns: columns
                .iter()
                .map(|col| col.iter().map(|v| one(v, cfg, depth + 1)).collect())
                .collect(),
        },
        C::Columns { .. } => return placeholder(),
        C::Embed { url, title } => match (embed(&url, cfg), embed_id(&url)) {
            (Embed::Allowed(_), Some(_)) => C::Embed { url, title },
            _ if embed_host(&url).is_some_and(|h| by_host(&h).is_some()) => C::Embed { url, title },
            _ => C::Cta(Link {
                label: if title.is_empty() { url.clone() } else { title },
                href: url,
            }),
        },
        b => b,
    };
    serde_json::to_value(b).unwrap_or_else(|_| placeholder())
}
