//! The one trait every calendar provider implements (BOOKING plan: ics-out, ics-in,
//! later google, caldav). Callers never branch on a provider's kind: an unsupported
//! direction answers `CalError::Unsupported`, and health is data for a banner, never a
//! gate on a booking decision.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::error::{CalError, Result};

/// A half-open UTC span in Unix milliseconds: `[start_ms, end_ms)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct Span {
    pub start_ms: i64,
    pub end_ms: i64,
}

impl Span {
    /// A span, or `Invalid` when it is empty or backwards.
    pub fn new(start_ms: i64, end_ms: i64) -> Result<Self> {
        if end_ms <= start_ms {
            return Err(CalError::Invalid("span ends before it starts".into()));
        }
        Ok(Self { start_ms, end_ms })
    }
    pub fn overlaps(&self, o: &Span) -> bool {
        self.start_ms < o.end_ms && o.start_ms < self.end_ms
    }
}

/// One booked entry a provider writes. `place` and `contact` are for the owner only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Stable id from the caller (e.g. the request id); the remote id derives from it.
    pub uid: String,
    pub span: Span,
    pub summary: String,
    pub place: String,
    pub contact: String,
}

/// Provider state for the admin banner.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Health {
    /// Not configured: nothing is consulted.
    Off,
    /// Last sync worked.
    Ok { last_good_ms: i64 },
    /// The last good copy is older than three sync periods (still used).
    Stale { last_good_ms: i64, error: String },
    /// Configured but never synced, or the last try failed with no good copy.
    Failing { error: String },
}

/// Read busy time, write booked entries, report health.
pub trait CalendarProvider: Send + Sync {
    /// Provider id (`ics-out`, `ics-in`, `fixture`, ...).
    fn id(&self) -> &str;
    /// Busy spans overlapping `range`, soonest first.
    fn busy(&self, range: Span) -> Result<Vec<Span>>;
    /// Create or update `entry`; returns the remote id.
    fn upsert(&self, entry: &Entry) -> Result<String>;
    /// Remove (cancel) a remote entry; unknown ids are not an error.
    fn remove(&self, remote_id: &str) -> Result<()>;
    fn health(&self) -> Health;
}

/// In-memory provider for tests (intake and others): seeded busy spans, written entries.
#[derive(Debug, Default)]
pub struct FixtureProvider {
    pub busy: Mutex<Vec<Span>>,
    pub entries: Mutex<BTreeMap<String, Entry>>,
}

impl FixtureProvider {
    pub fn with_busy(spans: &[Span]) -> Self {
        let p = Self::default();
        p.busy
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .extend(spans);
        p
    }
}

impl CalendarProvider for FixtureProvider {
    fn id(&self) -> &str {
        "fixture"
    }
    fn busy(&self, range: Span) -> Result<Vec<Span>> {
        let all = self.busy.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<Span> = all.iter().filter(|s| s.overlaps(&range)).copied().collect();
        out.sort();
        Ok(out)
    }
    fn upsert(&self, entry: &Entry) -> Result<String> {
        let id = format!("fixture-{}", entry.uid);
        let mut m = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        m.insert(id.clone(), entry.clone());
        Ok(id)
    }
    fn remove(&self, remote_id: &str) -> Result<()> {
        let mut m = self.entries.lock().unwrap_or_else(|e| e.into_inner());
        m.remove(remote_id);
        Ok(())
    }
    fn health(&self) -> Health {
        Health::Ok { last_good_ms: 0 }
    }
}
