//! Member background work on the K1-04 `jobs` table, partitioned from the plugin tick by
//! per-kind limits: [`crate::wire::queue`] never claims [`SCRUB_JOB`]; [`queue`] claims
//! only it. [`tick`] = re-enqueue pending scrubs, run them, sweep stale pending sign-ups.

use std::collections::HashMap;
use std::sync::Arc;

use lilith_auth::members::{ScrubJob, SCRUB_JOB};
use lilith_kernel::jobs::{Queue, QueueConfig, SystemClock, Worker};
use lilith_store::Store;

use super::{service, Hook};
use crate::state::AppState;

/// Attempts per scrub before it goes `dead` (the sweep never re-queues a dead key).
const ATTEMPTS: u32 = 5;

/// The plugin tick's limits: everything but [`SCRUB_JOB`].
pub fn plugin_cfg() -> QueueConfig {
    let limits = HashMap::from([(SCRUB_JOB.to_string(), 0)]);
    QueueConfig {
        limits,
        ..QueueConfig::default()
    }
}

/// The members queue: claims [`SCRUB_JOB`] only, one at a time.
pub fn queue(store: &Store) -> Queue {
    let limits = HashMap::from([(SCRUB_JOB.to_string(), 1)]);
    let cfg = QueueConfig {
        limits,
        default_limit: 0,
        ..QueueConfig::default()
    };
    Queue::new(store.clone(), Arc::new(SystemClock), cfg)
}

/// Queue `job` (a repeat with the same key is ignored).
pub fn enqueue(store: &Store, job: &ScrubJob) -> Result<(), String> {
    let q = queue(store);
    q.enqueue(job.kind, &job.payload, Some(&job.idem_key), ATTEMPTS)
        .map(|_| ())
        .map_err(|e| format!("{e:?}"))
}

/// What one [`tick`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ticked {
    pub scrubbed: usize,
    pub swept: usize,
}

/// One pass: re-enqueue every deleted-not-scrubbed member, drain the scrubs, then free
/// stale pending sign-ups. Never sleeps; the ticker calls it each minute.
pub fn tick(st: &AppState) -> Result<Ticked, String> {
    let m = service(st);
    let s = |e: lilith_auth::members::Error| e.to_string();
    for user in m.pending_scrubs(&st.store).map_err(s)? {
        let id = user.to_string();
        let job = ScrubJob {
            kind: SCRUB_JOB,
            payload: id.clone(),
            idem_key: id,
        };
        enqueue(&st.store, &job)?;
    }
    let (store, m2) = (st.store.clone(), m.clone());
    let worker = Worker::new(queue(&st.store)).on(SCRUB_JOB, move |j| {
        m2.run_scrub_job(&store, &Hook, &j.payload)
    });
    let scrubbed = worker.drain().map_err(|e| format!("{e:?}"))?;
    let swept = m.sweep_pending(&st.store, &Hook).map_err(s)?;
    Ok(Ticked { scrubbed, swept })
}

/// Run [`tick`] every minute on the current tokio runtime (none = no ticker).
pub fn spawn(st: AppState) {
    let Ok(rt) = tokio::runtime::Handle::try_current() else {
        return;
    };
    rt.spawn(async move {
        let every = std::time::Duration::from_secs(60);
        let mut iv = tokio::time::interval_at(tokio::time::Instant::now() + every, every);
        loop {
            iv.tick().await;
            let st = st.clone();
            if let Ok(Err(e)) = tokio::task::spawn_blocking(move || tick(&st)).await {
                tracing::warn!(error = %e, "members tick failed");
            }
        }
    });
}
