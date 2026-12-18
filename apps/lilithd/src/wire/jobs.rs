//! The plugin job ticker (split from wire/mod.rs at its line cap): the core job queue,
//! the per-minute [`tick`] over each [`super::RECURRING`] kind an enabled plugin handles,
//! and the clock helper.

use std::sync::Arc;

use lilith_kernel::jobs::{Queue, SystemClock, Worker};
use lilith_kernel::plugins::Plugins;
use lilith_store::Store;

use super::{members, RECURRING};

/// The job queue over the core `jobs` table (migrated at boot); member scrubs run on [`members::jobs::queue`].
pub fn queue(store: &Store) -> Queue {
    let cfg = members::jobs::plugin_cfg();
    Queue::new(store.clone(), Arc::new(SystemClock), cfg)
}
/// One tick: enqueue each [`RECURRING`] kind an enabled plugin handles, keyed `tick:<minute>` (a repeat tick is ignored), then drain the queue with the handlers enabled right now. A disabled plugin's kinds are held queued, not failed (SEC1-P4). Returns how many jobs ran.
pub fn tick(plugins: &Plugins, queue: &Queue, now_ms: i64) -> Result<usize, String> {
    let handlers = plugins.jobs().map_err(|e| e.to_string())?;
    let held = plugins.held_kinds().map_err(|e| e.to_string())?;
    let due = RECURRING.map(|k| handlers.iter().any(|h| h.kind == k).then_some(k));
    if due.iter().all(Option::is_none) {
        return Ok(0);
    }
    let key = format!("tick:{}", now_ms.div_euclid(60_000));
    for kind in due.into_iter().flatten() {
        queue
            .enqueue(kind, "", Some(&key), 3)
            .map_err(|e| format!("{e:?}"))?;
    }
    let mut worker = Worker::new(queue.clone()).hold(held);
    for h in handlers {
        let run = h.run;
        worker = worker.on(&h.kind, move |j| run(&j.payload));
    }
    worker.drain().map_err(|e| format!("{e:?}"))
}
/// Run [`tick`] every minute on the current tokio runtime (none = no ticker); the first waits a minute.
pub fn spawn_ticker(plugins: Arc<Plugins>, queue: Queue) {
    let Ok(rt) = tokio::runtime::Handle::try_current() else {
        return;
    };
    rt.spawn(async move {
        let every = std::time::Duration::from_secs(60);
        let mut iv = tokio::time::interval_at(tokio::time::Instant::now() + every, every);
        loop {
            iv.tick().await;
            let (p, q) = (plugins.clone(), queue.clone());
            let r = tokio::task::spawn_blocking(move || tick(&p, &q, now_ms())).await;
            if let Ok(Err(e)) = r {
                tracing::warn!(error = %e, "plugin tick failed");
            }
        }
    });
}
/// Milliseconds since the Unix epoch.
pub fn now_ms() -> i64 {
    let d = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    i64::try_from(d.as_millis()).unwrap_or(i64::MAX)
}
