//! Host ports: session + live RBAC, and the runs the crew is assigned to (crew tables are
//! walled to `crew_`, so the host reads runs for it).

use axum::http::HeaderMap;
use serde::Serialize;

/// Host services, read live per request.
pub trait Host: Send + Sync {
    /// The signed-in member id.
    fn who(&self, head: &HeaderMap) -> Option<String>;
    /// Does `member` hold `perm` right now?
    fn can(&self, member: &str, perm: &str) -> bool;
}

/// A run as the crew sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RunRef {
    pub id: String,
    pub title: String,
    /// Local day, `YYYY-MM-DD`.
    pub day: String,
    /// Open for booking and not cancelled.
    pub open: bool,
    /// Vehicle seats (None = no seat limit known).
    pub seats: Option<i64>,
    /// Seats booked live now (held, pending, confirmed).
    pub booked: i64,
}

/// The runs source (the runs plugin's tables, read by the host).
pub trait Runs: Send + Sync {
    fn run(&self, id: &str) -> Option<RunRef>;
    /// Runs on or after `day`, soonest first.
    fn upcoming(&self, day: &str) -> Vec<RunRef>;
}

/// No runs source: nothing to assign to.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoRuns;

impl Runs for NoRuns {
    fn run(&self, _id: &str) -> Option<RunRef> {
        None
    }
    fn upcoming(&self, _day: &str) -> Vec<RunRef> {
        Vec::new()
    }
}
