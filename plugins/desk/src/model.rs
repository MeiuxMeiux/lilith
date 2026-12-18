//! Plain types and the state machine as data: [`TRANSITIONS`] lists every legal move
//! with the `desk.*` permission it needs. Anything not in the table is illegal.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

macro_rules! words {
    ($t:ident { $($v:ident = $w:literal),+ }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $t { $($v),+ }
        impl $t {
            pub const ALL: &'static [$t] = &[$($t::$v),+];
            pub fn as_str(self) -> &'static str {
                match self { $($t::$v => $w),+ }
            }
        }
        impl fmt::Display for $t {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }
        impl FromStr for $t {
            type Err = String;
            fn from_str(s: &str) -> Result<Self, String> {
                match s { $($w => Ok($t::$v),)+ _ => Err(format!("unknown {}: {s}", stringify!($t))) }
            }
        }
    };
}

words!(State {
    Pitch = "pitch",
    Accepted = "accepted",
    Draft = "draft",
    Pending = "pending",
    Published = "published",
    Rejected = "rejected"
});
words!(Kind {
    News = "news",
    Feature = "feature",
    Column = "column",
    Opinion = "opinion",
    Guide = "guide"
});
words!(Origin { Human = "human", Machine = "machine" });
words!(Action {
    Accept = "accept",
    Start = "start",
    Submit = "submit",
    Return = "return",
    Publish = "publish",
    Reject = "reject"
});

/// Read a story (and its checklist).
pub const VIEW: &str = "desk.view";
/// File a pitch.
pub const PITCH: &str = "desk.pitch";
/// Edit draft fields (and file machine drafts).
pub const WRITE: &str = "desk.write";
/// Take the review lock, read the checklist, manage draft links.
pub const REVIEW: &str = "desk.review";

/// One legal move: `action` takes a story `from` -> `to` for holders of `perm`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub action: Action,
    pub from: State,
    pub to: State,
    pub perm: &'static str,
}

const fn t(action: Action, from: State, to: State, perm: &'static str) -> Transition {
    Transition {
        action,
        from,
        to,
        perm,
    }
}

/// Every legal transition. Published and rejected are terminal.
pub const TRANSITIONS: &[Transition] = &[
    t(Action::Accept, State::Pitch, State::Accepted, "desk.accept"),
    t(Action::Start, State::Accepted, State::Draft, "desk.write"),
    t(Action::Submit, State::Draft, State::Pending, "desk.write"),
    t(Action::Return, State::Pending, State::Draft, "desk.review"),
    t(
        Action::Publish,
        State::Pending,
        State::Published,
        "desk.publish",
    ),
    t(Action::Reject, State::Pitch, State::Rejected, "desk.reject"),
    t(
        Action::Reject,
        State::Accepted,
        State::Rejected,
        "desk.reject",
    ),
    t(Action::Reject, State::Draft, State::Rejected, "desk.reject"),
    t(
        Action::Reject,
        State::Pending,
        State::Rejected,
        "desk.reject",
    ),
];

/// The legal move for `action` out of `from`, if any.
pub fn find(from: State, action: Action) -> Option<Transition> {
    TRANSITIONS
        .iter()
        .copied()
        .find(|t| t.from == from && t.action == action)
}

/// One story as stored. `body` is a JSON array of content blocks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Story {
    pub id: String,
    pub kind: Kind,
    pub origin: Origin,
    pub state: State,
    pub headline: String,
    pub byline: String,
    pub splash: String,
    pub body: serde_json::Value,
    pub author: String,
    pub node_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Draft fields an editor may change (all optional; `None` keeps the stored value).
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Edit {
    pub headline: Option<String>,
    pub byline: Option<String>,
    pub splash: Option<String>,
    pub body: Option<serde_json::Value>,
}
