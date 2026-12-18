//! Claiming: leases, crashed-worker takeover, per-kind concurrency limits.

use std::collections::HashMap;

use lilith_store::{params, ToSql, Ulid};

use super::queue::ms;
use super::{Error, Job, Queue};

/// How many due rows one claim inspects before giving up for this round.
const SCAN: i64 = 256;

impl Queue {
    /// Lease the next due job whose kind is under its concurrency limit, if any.
    /// Expired leases (crashed workers) are taken over; one already at `max_attempts`
    /// goes to `dead` instead.
    pub fn claim(&self) -> Result<Option<Job>, Error> {
        self.claim_except(&[])
    }

    /// [`Queue::claim`], skipping every job whose kind is in `held` (a disabled
    /// plugin's kinds): they stay as they are, no attempt burned, until claimable again.
    pub fn claim_except(&self, held: &[String]) -> Result<Option<Job>, Error> {
        let now = self.now();
        let lease = Ulid::new().to_string();
        let until = now.saturating_add(ms(self.cfg.lease_ms));
        Ok(self.store.write(|c| {
            c.execute(
                "UPDATE jobs SET status = 'dead', last_error = 'lease expired',
                 lease_owner = NULL, lease_until = NULL, updated_at = ?1
                 WHERE status = 'running' AND lease_until <= ?1 AND attempts >= max_attempts",
                params![now],
            )?;
            let running: Vec<(String, i64)> = c.all(
                "SELECT kind, COUNT(*) FROM jobs WHERE status = 'running'
                 AND lease_until > ?1 GROUP BY kind",
                params![now],
            )?;
            let mut running: HashMap<String, i64> = running.into_iter().collect();
            let marks: Vec<String> = (0..held.len()).map(|i| format!("?{}", i + 3)).collect();
            let skip = match marks.is_empty() {
                true => String::new(),
                false => format!("AND kind NOT IN ({})", marks.join(", ")),
            };
            let sql = format!(
                "SELECT id, kind FROM jobs WHERE ((status = 'queued' AND run_at <= ?1)
                 OR (status = 'running' AND lease_until <= ?1)) {skip}
                 ORDER BY run_at, id LIMIT ?2"
            );
            let mut args: Vec<&dyn ToSql> = vec![&now, &SCAN];
            args.extend(held.iter().map(|k| k as &dyn ToSql));
            let due: Vec<(String, String)> = c.all(&sql, args.as_slice())?;
            for (id, kind) in due {
                let limit = self.cfg.limits.get(&kind).copied();
                let limit = i64::from(limit.unwrap_or(self.cfg.default_limit));
                let busy = running.entry(kind).or_insert(0);
                if *busy >= limit {
                    continue;
                }
                c.execute(
                    "UPDATE jobs SET status = 'running', attempts = attempts + 1,
                     lease_owner = ?2, lease_until = ?3, updated_at = ?1 WHERE id = ?4",
                    params![now, lease, until, id],
                )?;
                let (id, kind, payload, attempts): (String, String, String, u32) = c.one(
                    "SELECT id, kind, payload, attempts FROM jobs WHERE id = ?1",
                    params![id],
                )?;
                let lease = lease.clone();
                return Ok(Some(Job {
                    id,
                    kind,
                    payload,
                    attempts,
                    lease,
                }));
            }
            Ok(None)
        })?)
    }
}
