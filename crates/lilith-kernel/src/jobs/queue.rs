//! The queue handle: enqueue, complete, fail, state (claim lives in `claim.rs`).

use std::sync::Arc;

use lilith_store::{params, Store, Ulid};

use super::{Clock, Enqueued, Error, Job, JobState, QueueConfig};

const MAX_ERROR: usize = 2_000;

/// The durable queue. Cheap to clone.
#[derive(Clone)]
pub struct Queue {
    pub(super) store: Store,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) cfg: Arc<QueueConfig>,
}

impl std::fmt::Debug for Queue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Queue")
            .field("cfg", &self.cfg)
            .finish_non_exhaustive()
    }
}

pub(super) fn ms(v: u64) -> i64 {
    i64::try_from(v).unwrap_or(i64::MAX)
}

impl Queue {
    /// A queue over a store whose file already ran [`super::migrate`].
    pub fn new(store: Store, clock: Arc<dyn Clock>, cfg: QueueConfig) -> Self {
        Self {
            store,
            clock,
            cfg: Arc::new(cfg),
        }
    }

    pub(super) fn now(&self) -> i64 {
        ms(self.clock.now_ms())
    }

    /// Add a job due now. With `idem_key`, a second enqueue of the same kind and key is
    /// ignored and returns the existing job's id.
    pub fn enqueue(
        &self,
        kind: &str,
        payload: &str,
        idem_key: Option<&str>,
        max_attempts: u32,
    ) -> Result<Enqueued, Error> {
        if kind.is_empty() || max_attempts == 0 {
            return Err(Error::Invalid("kind is empty or max_attempts is 0".into()));
        }
        let (id, now) = (Ulid::new().to_string(), self.now());
        Ok(self.store.write(|c| {
            let n = c.execute(
                "INSERT OR IGNORE INTO jobs (id, kind, payload, idem_key, max_attempts,
                 run_at, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?6)",
                params![id, kind, payload, idem_key, max_attempts, now],
            )?;
            if n == 1 {
                return Ok(Enqueued { id, inserted: true });
            }
            let (id,): (String,) = c.one(
                "SELECT id FROM jobs WHERE kind = ?1 AND idem_key = ?2",
                params![kind, idem_key],
            )?;
            Ok(Enqueued {
                id,
                inserted: false,
            })
        })?)
    }

    /// Mark done. False if the lease was lost (expired and taken over).
    pub fn complete(&self, job: &Job) -> Result<bool, Error> {
        let now = self.now();
        Ok(self.store.write(|c| {
            c.execute(
                "UPDATE jobs SET status = 'done', lease_owner = NULL, lease_until = NULL,
                 updated_at = ?1 WHERE id = ?2 AND status = 'running' AND lease_owner = ?3",
                params![now, job.id, job.lease],
            )
        })? == 1)
    }

    /// Record a failure: back off and requeue, or `dead` past `max_attempts`.
    /// False if the lease was lost.
    pub fn fail(&self, job: &Job, error: &str) -> Result<bool, Error> {
        let now = self.now();
        let delay = self.cfg.backoff.delay_ms(&job.id, job.attempts);
        let error: String = error.chars().take(MAX_ERROR).collect();
        Ok(self.store.write(|c| {
            c.execute(
                "UPDATE jobs SET status = CASE WHEN attempts >= max_attempts
                 THEN 'dead' ELSE 'queued' END, run_at = ?2, last_error = ?3,
                 lease_owner = NULL, lease_until = NULL, updated_at = ?1
                 WHERE id = ?4 AND status = 'running' AND lease_owner = ?5",
                params![now, now.saturating_add(ms(delay)), error, job.id, job.lease],
            )
        })? == 1)
    }

    /// Stored state of one job, or `None` if no such id.
    pub fn state(&self, id: &str) -> Result<Option<JobState>, Error> {
        let row: Option<(String, u32, Option<String>, i64)> = self.store.read(|c| {
            c.opt(
                "SELECT status, attempts, last_error, run_at FROM jobs WHERE id = ?1",
                params![id],
            )
        })?;
        Ok(row.map(|(status, attempts, last_error, run_at)| JobState {
            status,
            attempts,
            last_error,
            run_at,
        }))
    }
}
