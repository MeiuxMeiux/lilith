//! Closed sets: ticket kind, status (with its transitions table) and reporter.

use serde::Serialize;

macro_rules! closed_set {
    ($name:ident { $($v:ident => $s:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
        #[serde(rename_all = "snake_case")]
        pub enum $name { $($v),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$(Self::$v),+];
            pub fn as_str(self) -> &'static str {
                match self { $(Self::$v => $s),+ }
            }
            pub fn parse(s: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.as_str() == s)
            }
        }
    };
}

closed_set!(Kind { Bug => "bug", Question => "question", Idea => "idea" });
closed_set!(Status {
    New => "new",
    Triaged => "triaged",
    InProgress => "in_progress",
    Resolved => "resolved",
    Wontfix => "wontfix",
});

use Status::*;

/// Every allowed move. Anything not listed (including staying put) is refused.
/// Resolved and wontfix only reopen, and only to triaged.
pub const TRANSITIONS: &[(Status, Status)] = &[
    (New, Triaged),
    (New, InProgress),
    (New, Resolved),
    (New, Wontfix),
    (Triaged, InProgress),
    (Triaged, Resolved),
    (Triaged, Wontfix),
    (InProgress, Triaged),
    (InProgress, Resolved),
    (InProgress, Wontfix),
    (Resolved, Triaged),
    (Wontfix, Triaged),
];

impl Status {
    /// True if the transitions table allows `self -> to`.
    pub fn can_move(self, to: Status) -> bool {
        TRANSITIONS.contains(&(self, to))
    }
}

/// Who filed a ticket: a signed-in user id, or the sha256 of an anonymous token
/// (the raw token is never stored).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reporter {
    User(String),
    Anon(String),
}

impl Reporter {
    /// An anonymous reporter from its raw token; only the hash is kept.
    pub fn anonymous(token: &str) -> Self {
        Self::Anon(lilith_storage::sha256_hex(token.as_bytes()))
    }

    pub(crate) fn parts(&self) -> (&'static str, &str) {
        match self {
            Self::User(u) => ("user", u),
            Self::Anon(h) => ("anon", h),
        }
    }

    pub(crate) fn from_parts(kind: &str, who: String) -> Self {
        if kind == "user" {
            Self::User(who)
        } else {
            Self::Anon(who)
        }
    }
}
