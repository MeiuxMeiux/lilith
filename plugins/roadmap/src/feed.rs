//! JSON outputs: the public API and a JSON Feed 1.1. Both start from
//! [`Board::public_items`]; serde_json escapes every string.

use serde_json::{json, Value};

use crate::board::{Board, Result};

impl Board {
    /// The public items as JSON, with live vote counts when voting is on.
    pub fn api(&self) -> Result<Value> {
        let counts = if self.voting()? {
            Some(self.counts()?)
        } else {
            None
        };
        let items: Vec<Value> = self
            .public_items()?
            .into_iter()
            .map(|i| {
                let votes = counts.as_ref().map(|c| c.get(&i.id).copied().unwrap_or(0));
                let mut v = json!(i);
                if let (Some(n), Some(o)) = (votes, v.as_object_mut()) {
                    o.insert("votes".into(), json!(n));
                }
                v
            })
            .collect();
        Ok(json!({ "items": items }))
    }

    /// JSON Feed 1.1 of public items, most recently changed first.
    pub fn feed(&self) -> Result<Value> {
        let mut v = self.public_items()?;
        v.sort_by(|a, b| b.updated_at.cmp(&a.updated_at).then(a.id.cmp(&b.id)));
        let items: Vec<Value> = v
            .into_iter()
            .map(|i| {
                json!({
                    "id": i.id,
                    "title": i.title,
                    "content_text": format!("Status: {}", i.status.as_str()),
                    "tags": i.tags,
                })
            })
            .collect();
        Ok(json!({
            "version": "https://jsonfeed.org/version/1.1",
            "title": "Roadmap",
            "items": items,
        }))
    }
}
