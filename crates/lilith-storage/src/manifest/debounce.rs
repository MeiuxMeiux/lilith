//! Debounced manifest writes: many changes, one put.
//!
//! A bucket becomes due once it has been quiet for `quiet_ms`, or once its oldest
//! unwritten change is `max_wait_ms` old (so a steady trickle still gets written).

use std::collections::BTreeMap;
use std::sync::Mutex;

use super::{Index, Result};
use crate::ObjectStore;

/// Per-bucket pending-change tracker.
#[derive(Debug)]
pub struct Debouncer {
    quiet_ms: i64,
    max_wait_ms: i64,
    /// bucket -> (first unwritten change, latest change)
    pending: Mutex<BTreeMap<String, (i64, i64)>>,
}

impl Debouncer {
    /// New tracker; `max_wait_ms` is raised to at least `quiet_ms`.
    pub fn new(quiet_ms: i64, max_wait_ms: i64) -> Self {
        Self {
            quiet_ms,
            max_wait_ms: max_wait_ms.max(quiet_ms),
            pending: Mutex::new(BTreeMap::new()),
        }
    }

    /// Note a change to `bucket` at `now_ms`.
    pub fn changed(&self, bucket: &str, now_ms: i64) {
        let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        let slot = p.entry(bucket.to_owned()).or_insert((now_ms, now_ms));
        slot.1 = slot.1.max(now_ms);
    }

    /// Buckets whose manifest should be written at `now_ms`.
    pub fn due(&self, now_ms: i64) -> Vec<String> {
        let p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        p.iter()
            .filter(|(_, &(first, last))| {
                now_ms - last >= self.quiet_ms || now_ms - first >= self.max_wait_ms
            })
            .map(|(b, _)| b.clone())
            .collect()
    }

    /// If `bucket` is due, write its manifest (one put) and clear it; `true` if written.
    /// On failure the bucket stays pending and is retried on the next tick.
    pub fn tick(
        &self,
        now_ms: i64,
        index: &Index,
        bucket: &str,
        objects: &dyn ObjectStore,
    ) -> Result<bool> {
        if !self.due(now_ms).iter().any(|b| b == bucket) {
            return Ok(false);
        }
        index.write_manifest(bucket, objects)?;
        let mut p = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        // A change noted after we read the table keeps the bucket pending.
        if p.get(bucket).is_some_and(|&(_, last)| last <= now_ms) {
            p.remove(bucket);
        }
        Ok(true)
    }
}
