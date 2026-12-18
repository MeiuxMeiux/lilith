//! `reconcile`: compare the database to the bucket by key. Explicit, counted, rate
//! limited, logged, read-only against the bucket (heads only, never list or delete).

use lilith_store::{params, Conn};

use super::{check_bucket, Index, ManifestError, Result};
use crate::{ObjectKey, ObjectStore};

/// Minimum spacing between reconciles of one bucket, unless an owner forces it.
pub const RECONCILE_INTERVAL_MS: i64 = 24 * 60 * 60 * 1000;

/// An owner's override of the 24 h limit. The caller builds it only after checking the
/// actor's `owner` role live in the database; the actor is written to the log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerForce {
    actor: String,
}

impl OwnerForce {
    /// `actor` is the owner's user id (non-empty).
    pub fn new(actor: &str) -> Result<Self> {
        if actor.trim().is_empty() {
            return Err(ManifestError::BadRecord(
                "force needs an owner actor".into(),
            ));
        }
        Ok(Self {
            actor: actor.to_owned(),
        })
    }
}

/// Why a reconcile runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Trigger {
    /// Normal run: refused if the bucket was reconciled within the last 24 h.
    Scheduled,
    /// Owner override: always runs, logged with the actor.
    Forced(OwnerForce),
}

/// What reconcile found. Nothing is deleted or rewritten.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Drift {
    pub bucket: String,
    /// Rows checked (one head each).
    pub checked: u64,
    /// Recorded in the database, absent from the bucket.
    pub missing: Vec<String>,
    /// Present, but the bucket's size differs from the recorded size.
    pub size_mismatch: Vec<String>,
    pub forced: bool,
}

impl Index {
    /// Reconcile `bucket` against `objects` at `now_ms` (injected clock).
    pub fn reconcile(
        &self,
        bucket: &str,
        objects: &dyn ObjectStore,
        trigger: &Trigger,
        now_ms: i64,
    ) -> Result<Drift> {
        check_bucket(bucket)?;
        if *trigger == Trigger::Scheduled {
            self.store.read(|c| too_soon(c, bucket, now_ms))??;
        }
        let rows: Vec<(String, i64)> = self.store.read(|c| {
            c.all(
                "SELECT key, size FROM storage_objects WHERE bucket = ?1 ORDER BY key",
                params![bucket],
            )
        })?;
        let mut drift = Drift {
            bucket: bucket.to_owned(),
            forced: matches!(trigger, Trigger::Forced(_)),
            ..Drift::default()
        };
        for (key, size) in rows {
            drift.checked += 1;
            match objects.head(&ObjectKey::parse(&key)?)? {
                None => drift.missing.push(key),
                Some(m) if i64::try_from(m.size).ok() != Some(size) => {
                    drift.size_mismatch.push(key)
                }
                Some(_) => {}
            }
        }
        let actor = match trigger {
            Trigger::Forced(f) => Some(f.actor.clone()),
            Trigger::Scheduled => None,
        };
        let n = |v: usize| i64::try_from(v).unwrap_or(i64::MAX);
        self.store.write(|c| {
            if actor.is_none() {
                // Re-check inside the write transaction: two racing runs log only once.
                if let Err(e) = too_soon(c, bucket, now_ms)? {
                    return Ok(Err(e));
                }
            }
            c.execute(
                "INSERT INTO storage_reconciles
                 (bucket, at_ms, forced, actor, checked, missing, size_drift)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    bucket,
                    now_ms,
                    i64::from(drift.forced),
                    actor,
                    n(drift.checked as usize),
                    n(drift.missing.len()),
                    n(drift.size_mismatch.len())
                ],
            )?;
            Ok(Ok(()))
        })??;
        Ok(drift)
    }
}

/// `Ok(Err(TooSoon))` if `bucket` was reconciled less than 24 h before `now_ms`.
fn too_soon(c: &Conn<'_>, bucket: &str, now_ms: i64) -> lilith_store::Result<Result<()>> {
    let last: Option<(i64,)> = c.opt(
        "SELECT MAX(at_ms) FROM storage_reconciles WHERE bucket = ?1 HAVING COUNT(*) > 0",
        params![bucket],
    )?;
    Ok(match last {
        Some((last_ms,)) if now_ms - last_ms < RECONCILE_INTERVAL_MS => {
            Err(ManifestError::TooSoon {
                bucket: bucket.to_owned(),
                last_ms,
                next_ms: last_ms + RECONCILE_INTERVAL_MS,
            })
        }
        _ => Ok(()),
    })
}
