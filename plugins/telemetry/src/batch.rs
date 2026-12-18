//! Wire types and errors: what a client sends ([`Batch`] of [`Incoming`] events) and
//! what ingest reports back. The install id is checked for shape and never stored.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Milliseconds since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// Max events in one batch.
pub const MAX_BATCH: usize = 100;

/// Telemetry errors; nothing panics.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("telemetry store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("bad request: {0}")]
    Bad(&'static str),
}

pub type Result<T> = std::result::Result<T, Error>;

/// One event as a client sends it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Incoming {
    pub name: String,
    #[serde(default)]
    pub props: BTreeMap<String, Value>,
}

/// One batch: a client-random install id (never stored) and its events.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Batch {
    pub install_id: String,
    pub events: Vec<Incoming>,
}

/// What ingest kept and dropped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Report {
    pub accepted: usize,
    pub rejected: usize,
}

/// Install ids are 16..=64 chars of `[A-Za-z0-9-]` (a UUID fits).
pub fn valid_install_id(id: &str) -> bool {
    (16..=64).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}
