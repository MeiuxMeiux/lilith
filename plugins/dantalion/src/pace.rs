//! Worker pacing settings and the result of one step.

use serde::Serialize;

/// Politeness and pacing, all milliseconds except `limit` (items per page).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pace {
    /// Least time between two requests to one source.
    pub gap_ms: i64,
    pub limit: usize,
    /// How long a finished pass rests before a new pass picks up newer items.
    pub refresh_ms: i64,
    /// First wait after a failure; doubles per failure up to 64x.
    pub backoff_ms: i64,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            gap_ms: 1_000,
            limit: 100,
            refresh_ms: 6 * 3_600_000,
            backoff_ms: 60_000,
        }
    }
}

/// What one step did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    /// Nothing is due.
    Idle,
    Fetched {
        community: String,
        kind: &'static str,
        items: usize,
        done: bool,
    },
    Failed {
        community: String,
        kind: &'static str,
        error: String,
    },
}
