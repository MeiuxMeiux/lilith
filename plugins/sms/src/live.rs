//! The state token. A [`Live`] is the only way to reach a provider, and only
//! `Sms::mode` makes one (private fields, no public constructor), never in `off`,
//! `capped`, `down` or `not_set_up`.

use crate::provider::Pinned;
use crate::State;

/// Proof that the state allowed provider access when it was read.
#[derive(Debug)]
pub struct Live<'a> {
    pinned: Pinned<'a>,
    state: State,
}

impl<'a> Live<'a> {
    pub(crate) fn new(pinned: Pinned<'a>, state: State) -> Self {
        Self { pinned, state }
    }
    /// The pinned provider.
    pub fn provider(&self) -> &Pinned<'a> {
        &self.pinned
    }
    pub fn state(&self) -> State {
        self.state
    }
}

/// What the current state allows.
#[derive(Debug)]
pub enum Mode<'a> {
    Live(Live<'a>),
    /// No provider handle exists in this branch.
    Inert(State),
}
