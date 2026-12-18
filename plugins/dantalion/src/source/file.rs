//! Offline import: a dump file (a JSON array, `{"data": [...]}` or one object per line)
//! read once at open. Objects with no id or time are counted and skipped. An object
//! without a community field belongs to the community asked for (single-community dump).

use std::path::Path;

use serde_json::Value;

use super::{window, PageReq, Source};
use crate::item::RawItem;

/// A dump file as a source.
#[derive(Debug, Clone)]
pub struct FileSource {
    id: String,
    objects: Vec<Value>,
    skipped: usize,
}

fn objects(text: &str) -> (Vec<Value>, usize) {
    let whole = match serde_json::from_str::<Value>(text.trim()) {
        Ok(Value::Array(v)) => Some(v),
        Ok(Value::Object(mut o)) => match o.remove("data") {
            Some(Value::Array(v)) => Some(v),
            Some(_) | None => Some(vec![Value::Object(o)]),
        },
        _ => None,
    };
    if let Some(v) = whole {
        return (v, 0);
    }
    let mut bad = 0;
    let lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let v = lines
        .filter_map(|l| serde_json::from_str::<Value>(l).map_err(|_| bad += 1).ok())
        .collect();
    (v, bad)
}

impl FileSource {
    /// Read `path` now; a missing or unreadable file is an error here, not per page.
    pub fn open(id: &str, path: &Path) -> std::result::Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("read dump: {}", e.kind()))?;
        Ok(Self::from_text(id, &text))
    }

    /// A dump already in memory (tests, uploads).
    pub fn from_text(id: &str, text: &str) -> Self {
        let (objects, bad) = objects(text);
        let skipped = bad + objects.iter().filter(|o| !o.is_object()).count();
        Self {
            id: id.into(),
            objects,
            skipped,
        }
    }

    /// Lines or values that could not be parsed at all.
    pub fn skipped(&self) -> usize {
        self.skipped
    }
}

impl Source for FileSource {
    fn id(&self) -> &str {
        &self.id
    }

    fn page(&self, req: &PageReq<'_>) -> std::result::Result<Vec<RawItem>, String> {
        let items = self
            .objects
            .iter()
            .filter_map(|o| RawItem::from_json(o, None, req.community))
            .collect();
        Ok(window(items, req))
    }
}
