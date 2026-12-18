//! Item status: a board column, done, or archived (hidden, never deleted).

use serde::Serialize;

/// Board column (or done/archived).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Now,
    Next,
    Later,
    Done,
    Archived,
}

impl Status {
    pub const ALL: [Status; 5] = [
        Self::Now,
        Self::Next,
        Self::Later,
        Self::Done,
        Self::Archived,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Now => "now",
            Self::Next => "next",
            Self::Later => "later",
            Self::Done => "done",
            Self::Archived => "archived",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|v| v.as_str() == s)
    }
}
