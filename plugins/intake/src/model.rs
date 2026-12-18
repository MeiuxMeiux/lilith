//! Value types: the clock, the live settings source and the rows callers read back.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use lilith_store::Ulid;

use crate::machine::Status;

/// Milliseconds since the Unix epoch. Injected so tests never sleep.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The newest saved settings JSON, read on every booking (the host's settings table).
pub type Settings = Arc<dyn Fn() -> Option<String> + Send + Sync>;

/// The real clock.
pub fn system_clock() -> Clock {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
    })
}

/// Longest accepted contact, need and source (characters).
pub const MAX_CONTACT: usize = 320;
pub const MAX_NEED: usize = 4000;
pub const MAX_SOURCE: usize = 64;

/// A public-form submission, already past the host's bot check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewInquiry<'a> {
    /// How to reach the person (plain text; rendered server-side, never as HTML).
    pub contact: &'a str,
    /// What they need.
    pub need: &'a str,
    /// Where the inquiry came from (form id, campaign).
    pub source: &'a str,
}

/// One inquiry as stored.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inquiry {
    pub id: Ulid,
    pub contact: String,
    pub need: String,
    pub source: String,
    /// The bot check called it "suspect": a person should look before replying.
    pub flagged: bool,
    pub status: Status,
    pub created_ms: i64,
}

/// One status change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub action: String,
    pub from: Option<String>,
    pub to: String,
    pub at_ms: i64,
}

/// One frozen quote revision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuoteRev {
    pub id: Ulid,
    pub rev: i64,
    /// The lilith-pricing quote exactly as priced (integer cents).
    pub quote: lilith_pricing::Quote,
    pub total_cents: i64,
    pub expires_ms: i64,
}

/// A booked slot and the project it opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booking {
    pub id: Ulid,
    pub project: Ulid,
    pub quote: Ulid,
    pub start_ms: i64,
    pub end_ms: i64,
    /// Owner-local date and the time zone it was computed in.
    pub day: String,
    pub tz: String,
}
