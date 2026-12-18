//! Polls (card N7-03): a poll is a content block referenced by id and rendered through
//! the skin block model (escape by construction). Single or multi choice (max picks),
//! an optional close time off the host clock, results shown always / after the viewer
//! voted / after close. Voters are members (A2-09, live check, banned refused, one
//! ballot, change allowed until close when configured) or, on guest polls, guests with
//! a first-party random id, gated by a honeypot, a rate limit and the K1-09 PoW
//! (host-wired [`PowCheck`]). Ballots are never deleted; counts are cached in the
//! ballot transaction and [`Polls::recount`] rebuilds them from the rows.

mod cast;
mod create;
mod guest;
mod read;
mod render;
mod results;

use std::fmt;
use std::sync::Arc;

use axum::http::StatusCode;

pub use create::{NewPoll, Poll, MAX_OPTIONS};
pub use guest::GuestBallot;
pub use results::Results;

use crate::comments::{Comments, Error, Limiter};

/// K1-09 proof-of-work check `(challenge, solution)`, host-wired to the kernel `Pow`
/// verifier (spends the challenge on success).
pub type PowCheck = Arc<dyn Fn(&str, &str) -> bool + Send + Sync>;

/// When results are shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Visibility {
    Always,
    /// Once the viewer has a ballot, or the poll closed.
    AfterVote,
    /// Only once the poll closed (needs a close time).
    AfterClose,
}

/// Who may vote.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Voters {
    /// Signed-in members only.
    Member,
    /// Members, plus guests that pass the honeypot, rate limit and PoW.
    Guest,
}

/// Who is looking at (or casting on) a poll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer<'a> {
    Anonymous,
    Member(&'a str),
    /// A guest by its first-party random id (see [`Polls::guest_id`]).
    Guest(&'a str),
}

/// Poll errors: two of their own, the rest shared with the community crate.
#[derive(Debug, thiserror::Error)]
pub enum PollError {
    #[error("poll {0} not found")]
    NoPoll(String),
    #[error("the poll is closed")]
    Closed,
    #[error(transparent)]
    Community(#[from] Error),
}

impl PollError {
    /// The HTTP status a host route answers with.
    pub fn status(&self) -> StatusCode {
        match self {
            Self::NoPoll(_) => StatusCode::NOT_FOUND,
            Self::Closed => StatusCode::CONFLICT,
            Self::Community(e) => e.status(),
        }
    }
}

impl From<lilith_store::Error> for PollError {
    fn from(e: lilith_store::Error) -> Self {
        Self::Community(e.into())
    }
}

pub type PollResult<T> = std::result::Result<T, PollError>;

/// The polls handle over the host's [`Comments`] (same store, clock, lineage and
/// member ports). Cheap to clone.
#[derive(Clone)]
pub struct Polls {
    comments: Comments,
    members: Arc<Limiter>,
    guests: Arc<Limiter>,
    pow: PowCheck,
}

impl fmt::Debug for Polls {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Polls").finish_non_exhaustive()
    }
}

impl Polls {
    /// Polls over `comments`. Members: 30 ballots a minute. Guests: 5 a minute per
    /// client key and per guest id.
    pub fn new(comments: Comments, pow: PowCheck) -> Self {
        let clock = comments.ports.clock.clone();
        Self {
            members: Arc::new(Limiter::new(30, 60_000, clock.clone())),
            guests: Arc::new(Limiter::new(5, 60_000, clock)),
            comments,
            pow,
        }
    }

    /// Replace the member and guest rate limiters.
    pub fn with_limiters(mut self, members: Limiter, guests: Limiter) -> Self {
        self.members = Arc::new(members);
        self.guests = Arc::new(guests);
        self
    }

    fn now(&self) -> i64 {
        self.comments.now()
    }
}
