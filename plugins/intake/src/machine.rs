//! The inquiry state machine as data. `TRANSITIONS` is the whole table: anything not in
//! it is [`IntakeError::Illegal`]. Re-quoting a quoted inquiry is a legal self-step (a
//! new quote revision); spam can be restored to new; closed is terminal.

use crate::error::{IntakeError, Result};

/// Where an inquiry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    New,
    Quoted,
    Booked,
    Closed,
    Spam,
}

/// What someone asks an inquiry to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Quote,
    Book,
    Close,
    MarkSpam,
    Restore,
}

/// One legal step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub from: Status,
    pub action: Action,
    pub to: Status,
}

const fn t(from: Status, action: Action, to: Status) -> Transition {
    Transition { from, action, to }
}

/// Every legal transition.
pub const TRANSITIONS: &[Transition] = &[
    t(Status::New, Action::Quote, Status::Quoted),
    t(Status::Quoted, Action::Quote, Status::Quoted),
    t(Status::Quoted, Action::Book, Status::Booked),
    t(Status::New, Action::Close, Status::Closed),
    t(Status::Quoted, Action::Close, Status::Closed),
    t(Status::Booked, Action::Close, Status::Closed),
    t(Status::New, Action::MarkSpam, Status::Spam),
    t(Status::Quoted, Action::MarkSpam, Status::Spam),
    t(Status::Spam, Action::Restore, Status::New),
];

pub const STATUSES: &[Status] = &[
    Status::New,
    Status::Quoted,
    Status::Booked,
    Status::Closed,
    Status::Spam,
];

pub const ACTIONS: &[Action] = &[
    Action::Quote,
    Action::Book,
    Action::Close,
    Action::MarkSpam,
    Action::Restore,
];

impl Status {
    /// Stable lowercase name, as stored.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::New => "new",
            Status::Quoted => "quoted",
            Status::Booked => "booked",
            Status::Closed => "closed",
            Status::Spam => "spam",
        }
    }
    pub fn parse(s: &str) -> Option<Status> {
        STATUSES.iter().copied().find(|x| x.as_str() == s)
    }
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Quote => "quote",
            Action::Book => "book",
            Action::Close => "close",
            Action::MarkSpam => "spam",
            Action::Restore => "restore",
        }
    }
}

/// The transition for `action` from `from`, or the typed refusal.
pub fn next(from: Status, action: Action) -> Result<Transition> {
    TRANSITIONS
        .iter()
        .copied()
        .find(|x| x.from == from && x.action == action)
        .ok_or(IntakeError::Illegal {
            from: from.as_str(),
            action: action.as_str(),
        })
}
