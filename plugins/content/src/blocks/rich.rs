//! Rich-text spans: a run of text and its inline marks (stored data; mapped 1:1 to the
//! skin's marks in `lower.rs`).
use serde::{Deserialize, Serialize};

/// An inline mark on a rich-text span (stored data; mapped 1:1 to the skin's mark).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mark {
    Bold,
    Italic,
    Underline,
    Strike,
    Code,
    Link { href: String },
}

/// A run of text with its marks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Span {
    pub text: String,
    #[serde(default)]
    pub marks: Vec<Mark>,
}
