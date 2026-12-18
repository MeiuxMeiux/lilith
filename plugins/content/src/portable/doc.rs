//! The portable document (one per node) and loading every node's document from the store.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::blocks::ContentBlock;
use crate::revisions_diff::canonical;

/// Front matter plus body. `parent` is the parent's slug path ("" = root).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Doc {
    pub id: String,
    pub kind: String,
    pub slug: String,
    pub parent: String,
    #[serde(default)]
    pub title: String,
    pub status: String,
    #[serde(default)]
    pub order: i64,
    #[serde(default)]
    pub publish_at: Option<i64>,
    #[serde(default)]
    pub published_at: Option<i64>,
    #[serde(default)]
    pub settings: BTreeMap<String, String>,
    /// Image keys the body names (derived; recomputed on import).
    #[serde(default)]
    pub media: Vec<String>,
    #[serde(default)]
    pub body: Vec<Value>,
}

impl Doc {
    /// The node's slug path.
    pub fn path(&self) -> String {
        join(&self.parent, &self.slug)
    }
}

/// `parent/slug`, or `slug` at the root.
pub(super) fn join(parent: &str, slug: &str) -> String {
    if parent.is_empty() {
        slug.to_string()
    } else {
        format!("{parent}/{slug}")
    }
}

/// sha256 (lowercase hex) of the document's canonical JSON.
pub fn hash(d: &Doc) -> String {
    let v = serde_json::to_value(d).unwrap_or(Value::Null);
    let mut out = String::with_capacity(64);
    for b in Sha256::digest(canonical(&v).as_bytes()) {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

/// Image keys named by `body` (columns included), sorted and unique.
pub(super) fn media(body: &[Value]) -> Vec<String> {
    fn walk(v: &Value, out: &mut BTreeSet<String>) {
        match ContentBlock::parse(v) {
            Some(ContentBlock::Image(i)) => {
                out.insert(i.src);
            }
            Some(ContentBlock::Gallery { images }) => out.extend(images.into_iter().map(|i| i.src)),
            Some(ContentBlock::Columns { columns }) => {
                columns.iter().flatten().for_each(|b| walk(b, out))
            }
            _ => {}
        }
    }
    let mut out = BTreeSet::new();
    body.iter().for_each(|b| walk(b, &mut out));
    out.into_iter().collect()
}

/// The table as a stored block, when it is one (`list`/`cta` keep their fixture meaning).
pub(super) fn stored(kind: &str, b: &toml::Table) -> Option<serde_json::Value> {
    let v = serde_json::to_value(b)
        .ok()
        .filter(|_| kind != "list" && kind != "cta")?;
    serde_json::from_value::<crate::blocks::ContentBlock>(v.clone())
        .ok()
        .map(|_| v)
}
