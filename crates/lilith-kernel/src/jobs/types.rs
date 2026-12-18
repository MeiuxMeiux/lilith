//! Plain data types of the job queue.

use std::collections::HashMap;

use super::Backoff;

/// Queue tuning.
#[derive(Debug, Clone)]
pub struct QueueConfig {
    /// How long a claim holds a job before another worker may take it over.
    pub lease_ms: u64,
    pub backoff: Backoff,
    /// Running jobs allowed per kind; kinds not listed use `default_limit`.
    pub limits: HashMap<String, u32>,
    pub default_limit: u32,
}

impl Default for QueueConfig {
    fn default() -> Self {
        Self {
            lease_ms: 5 * 60 * 1_000,
            backoff: Backoff::default(),
            limits: HashMap::new(),
            default_limit: 4,
        }
    }
}

/// A claimed job. `lease` fences completion: only the current lease holder can finish it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Job {
    pub id: String,
    pub kind: String,
    pub payload: String,
    pub attempts: u32,
    pub lease: String,
}

/// Result of [`Queue::enqueue`]; `inserted` is false for a duplicate idempotency key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Enqueued {
    pub id: String,
    pub inserted: bool,
}

/// A job's stored state, for status pages and tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JobState {
    pub status: String,
    pub attempts: u32,
    pub last_error: Option<String>,
    pub run_at: i64,
}
