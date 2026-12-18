//! Request states, actions and the legal moves (data, as in BOOKING):
//! `new -> held | accepted | declined`; `held -> accepted | declined | expired` (and a
//! re-hold extends); `accepted -> cancelled`. A note never moves. Spam is kept, inert.

use serde::{Deserialize, Serialize};

use crate::error::{IntakeError, Result};

/// Where a request stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReqStatus {
    New,
    Held,
    Accepted,
    Declined,
    Cancelled,
    Expired,
    Spam,
}

/// What can happen to a request. `Expire` is the hold job's alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReqAction {
    Hold,
    Accept,
    Decline,
    Cancel,
    Expire,
    Note,
}

pub const REQ_STATUSES: [ReqStatus; 7] = {
    use ReqStatus::*;
    [New, Held, Accepted, Declined, Cancelled, Expired, Spam]
};

/// Every legal `(from, action, to)`; anything else is [`IntakeError::Illegal`].
pub const REQ_TRANSITIONS: [(ReqStatus, ReqAction, ReqStatus); 8] = {
    use ReqAction as A;
    use ReqStatus as S;
    [
        (S::New, A::Hold, S::Held),
        (S::New, A::Accept, S::Accepted),
        (S::New, A::Decline, S::Declined),
        (S::Held, A::Hold, S::Held),
        (S::Held, A::Accept, S::Accepted),
        (S::Held, A::Decline, S::Declined),
        (S::Held, A::Expire, S::Expired),
        (S::Accepted, A::Cancel, S::Cancelled),
    ]
};

impl ReqStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Held => "held",
            Self::Accepted => "accepted",
            Self::Declined => "declined",
            Self::Cancelled => "cancelled",
            Self::Expired => "expired",
            Self::Spam => "spam",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        REQ_STATUSES.into_iter().find(|x| x.as_str() == s)
    }
}

impl ReqAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hold => "hold",
            Self::Accept => "accept",
            Self::Decline => "decline",
            Self::Cancel => "cancel",
            Self::Expire => "expire",
            Self::Note => "note",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        use ReqAction::*;
        [Hold, Accept, Decline, Cancel, Expire, Note]
            .into_iter()
            .find(|x| x.as_str() == s)
    }
}

/// The status after `action` from `from`, or a typed refusal. A note stays put.
pub fn req_next(from: ReqStatus, action: ReqAction) -> Result<ReqStatus> {
    if action == ReqAction::Note {
        return Ok(from);
    }
    REQ_TRANSITIONS
        .iter()
        .find(|(f, a, _)| *f == from && *a == action)
        .map(|t| t.2)
        .ok_or(IntakeError::Illegal {
            from: from.as_str(),
            action: action.as_str(),
        })
}

/// A public request, already past the host's bot check. `details` is the optional
/// form fields as a JSON object of short strings.
#[derive(Debug, Clone, PartialEq)]
pub struct NewRequest<'a> {
    pub email: &'a str,
    pub name: &'a str,
    pub start_ms: i64,
    pub end_ms: i64,
    pub details: serde_json::Map<String, serde_json::Value>,
    pub source: &'a str,
}

/// One request as stored (read through `json_object`, so one column per field).
#[derive(Debug, Clone, PartialEq, Deserialize, Serialize)]
pub struct Request {
    pub id: String,
    pub email: String,
    pub name: String,
    pub details: serde_json::Value,
    pub source: String,
    pub flagged: bool,
    pub start_ms: i64,
    pub end_ms: i64,
    pub day: String,
    pub tz: String,
    pub status: String,
    pub hold_until_ms: i64,
    pub override_ok: bool,
    pub created_ms: i64,
}

/// One log row; the log doubles as the outbox other plugins read after a `seq`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct ReqEvent {
    pub seq: i64,
    pub request_id: String,
    pub action: String,
    pub from: Option<String>,
    pub to: String,
    pub actor: String,
    pub note: String,
    pub override_ok: bool,
    pub at_ms: i64,
}
