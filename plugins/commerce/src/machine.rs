//! The order state machine as data. `TRANSITIONS` is the whole table: anything not in
//! it is [`CommerceError::Illegal`]. Some steps also need a payment status (guard).

use lilith_pay::Status as Pay;

use crate::error::{CommerceError, Result};

/// Where an order is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    Draft,
    Placed,
    Paid,
    Fulfilling,
    Fulfilled,
    Cancelled,
    RefundPending,
    Refunded,
}

/// What someone asks an order to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Action {
    Place,
    Pay,
    Fulfil,
    Complete,
    Cancel,
    Refund,
}

/// One legal step. `needs_pay`: the payment status the order must have first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Transition {
    pub from: State,
    pub action: Action,
    pub to: State,
    pub needs_pay: Option<Pay>,
}

const fn t(from: State, action: Action, to: State, needs_pay: Option<Pay>) -> Transition {
    Transition {
        from,
        action,
        to,
        needs_pay,
    }
}

/// Every legal transition. Cancelling a paid order leaves a refund pending.
pub const TRANSITIONS: &[Transition] = &[
    t(State::Draft, Action::Place, State::Placed, None),
    t(State::Placed, Action::Pay, State::Paid, Some(Pay::Captured)),
    t(State::Paid, Action::Fulfil, State::Fulfilling, None),
    t(State::Fulfilling, Action::Complete, State::Fulfilled, None),
    t(State::Draft, Action::Cancel, State::Cancelled, None),
    t(State::Placed, Action::Cancel, State::Cancelled, None),
    t(State::Paid, Action::Cancel, State::RefundPending, None),
    t(
        State::RefundPending,
        Action::Refund,
        State::Refunded,
        Some(Pay::Refunded),
    ),
];

pub const STATES: &[State] = &[
    State::Draft,
    State::Placed,
    State::Paid,
    State::Fulfilling,
    State::Fulfilled,
    State::Cancelled,
    State::RefundPending,
    State::Refunded,
];

pub const ACTIONS: &[Action] = &[
    Action::Place,
    Action::Pay,
    Action::Fulfil,
    Action::Complete,
    Action::Cancel,
    Action::Refund,
];

const PAYS: &[Pay] = &[
    Pay::Pending,
    Pay::Authorized,
    Pay::Captured,
    Pay::PartiallyRefunded,
    Pay::Refunded,
    Pay::Voided,
];

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Draft => "draft",
            State::Placed => "placed",
            State::Paid => "paid",
            State::Fulfilling => "fulfilling",
            State::Fulfilled => "fulfilled",
            State::Cancelled => "cancelled",
            State::RefundPending => "refund_pending",
            State::Refunded => "refunded",
        }
    }
    pub fn parse(s: &str) -> Option<State> {
        STATES.iter().copied().find(|x| x.as_str() == s)
    }
}

impl Action {
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Place => "place",
            Action::Pay => "pay",
            Action::Fulfil => "fulfil",
            Action::Complete => "complete",
            Action::Cancel => "cancel",
            Action::Refund => "refund",
        }
    }
}

/// The transition for `action` from `from`, or the typed refusal.
pub fn next(from: State, action: Action) -> Result<Transition> {
    TRANSITIONS
        .iter()
        .copied()
        .find(|x| x.from == from && x.action == action)
        .ok_or(CommerceError::Illegal {
            from: from.as_str(),
            action: action.as_str(),
        })
}

pub(crate) fn parse_pay(s: &str) -> Option<Pay> {
    PAYS.iter().copied().find(|p| p.as_str() == s)
}
