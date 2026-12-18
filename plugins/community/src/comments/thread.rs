//! Reading a node's thread. Comments off at the node (own or inherited) hides the
//! thread. Deleted comments stay in place as tombstones so replies keep their parent.
//! Moderation (N7-04) visibility is applied when reading (see `read.rs`). HTML comes
//! from the skin renderer; the wrappers here carry only fixed classes and ULID ids.

use std::collections::HashMap;

use lilith_skin::render::Block;

use super::body::{Body, TOMBSTONE};

/// What a hidden comment shows to anyone but a moderator.
pub(super) const HIDDEN: &str = "[hidden by a moderator]";

/// One comment as read back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    pub id: String,
    pub parent: Option<String>,
    pub depth: i64,
    pub author: String,
    pub body: Body,
    pub mentions: Vec<String>,
    /// Awaiting review: only its author and moderators ever read it.
    pub held: bool,
    /// Hidden by a moderator: the body is withheld from everyone else.
    pub hidden: bool,
    /// Posted while shadow-limited: only its author and moderators read it.
    pub shadow: bool,
    pub created_at: i64,
    pub edited_at: Option<i64>,
    pub deleted: bool,
}

/// A node's comments in post order, with the tree shape.
#[derive(Debug, Clone, Default)]
pub struct Thread {
    pub comments: Vec<Comment>,
}

impl Thread {
    /// Direct replies to `parent` (`None` = top level), in post order.
    pub fn children(&self, parent: Option<&str>) -> Vec<&Comment> {
        self.comments
            .iter()
            .filter(|c| c.parent.as_deref() == parent)
            .collect()
    }

    /// The whole thread as nested lists; every body through the skin.
    pub fn html(&self) -> String {
        let mut kids: HashMap<Option<&str>, Vec<&Comment>> = HashMap::new();
        for c in &self.comments {
            kids.entry(c.parent.as_deref()).or_default().push(c);
        }
        list(&kids, None, 0)
    }
}

fn id_ok(id: &str) -> bool {
    id.len() == 26 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

fn list(kids: &HashMap<Option<&str>, Vec<&Comment>>, at: Option<&str>, depth: usize) -> String {
    let Some(cs) = kids.get(&at).filter(|v| !v.is_empty() && depth < 64) else {
        return String::new();
    };
    let mut h = String::from("<ol class=\"li-comments\">");
    for c in cs {
        let (class, inner) = if c.deleted {
            ("li-comment li-comment--deleted", para(TOMBSTONE))
        } else if c.hidden {
            ("li-comment li-comment--hidden", c.body.html())
        } else if c.held {
            ("li-comment li-comment--held", c.body.html())
        } else {
            ("li-comment", c.body.html())
        };
        let id = if id_ok(&c.id) { c.id.as_str() } else { "" };
        h.push_str(&format!("<li class=\"{class}\" id=\"c-{id}\">{inner}"));
        h.push_str(&list(kids, Some(&c.id), depth + 1));
        h.push_str("</li>");
    }
    h.push_str("</ol>");
    h
}

fn para(t: &str) -> String {
    Block::Paragraph { text: t.into() }.html()
}
