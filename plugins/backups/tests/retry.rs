//! A failed upload: the run row is `failed` (never `ok`), one alert fires, and the
//! real K1-04 queue reschedules `backups.run` with backoff.

use crate::common;

use std::sync::Arc;

use common::{last_run, Fixture};
use lilith_kernel::jobs::{self, ManualClock, Queue, QueueConfig, Worker};
use lilith_plugin_backups::{schedule_key, Backups, ALERT_TOPIC, JOB_KIND, MAX_ATTEMPTS};
use lilith_sdk::Plugin;
use lilith_storage::{
    ObjectKey, ObjectMeta, ObjectStore, OpCounts, PutOutcome, Result, SigningKey, StorageError,
};
use lilith_store::Store;

/// A bucket whose every write fails like an unreachable provider.
struct Down;

impl ObjectStore for Down {
    fn put(&self, _: &ObjectKey, _: &[u8]) -> Result<PutOutcome> {
        Err(StorageError::Transport("connection refused".into()))
    }
    fn get(&self, k: &ObjectKey) -> Result<Vec<u8>> {
        Err(StorageError::NotFound(k.as_str().into()))
    }
    fn head(&self, _: &ObjectKey) -> Result<Option<ObjectMeta>> {
        Ok(None)
    }
    fn delete(&self, _: &ObjectKey) -> Result<bool> {
        Ok(false)
    }
    fn sign_url(&self, _: &ObjectKey, _: u64, _: u64, _: &SigningKey) -> Result<String> {
        Err(StorageError::BadConfig("down"))
    }
    fn ops(&self) -> OpCounts {
        OpCounts::default()
    }
}

#[test]
fn failed_upload_marks_failed_alerts_and_retries() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    fx.insert(10);
    jobs::migrate(&fx.db).unwrap();
    let start = 1_800_000_000_000;
    let clock = ManualClock::at(start);
    let queue = Queue::new(
        Store::open(&fx.db).unwrap(),
        Arc::new(clock),
        QueueConfig::default(),
    );

    let plugin = Backups::new(Arc::new(fx.runner(Arc::new(Down))));
    let handler = plugin
        .jobs()
        .into_iter()
        .find(|h| h.kind == JOB_KIND)
        .unwrap();
    assert_eq!(handler.kind, JOB_KIND);
    let worker = Worker::new(queue.clone()).on(JOB_KIND, move |job| (handler.run)(&job.payload));

    let key = schedule_key(start);
    let job = queue
        .enqueue(JOB_KIND, "schedule", Some(&key), MAX_ATTEMPTS)
        .unwrap();
    assert!(
        !queue
            .enqueue(JOB_KIND, "schedule", Some(&key), MAX_ATTEMPTS)
            .unwrap()
            .inserted
    );
    let ran = worker.run_once().unwrap().expect("job was due");
    assert!(!ran.ok && ran.recorded);

    let state = queue.state(&job.id).unwrap().unwrap();
    assert_eq!((state.status.as_str(), state.attempts), ("queued", 1));
    assert!(
        state.run_at > i64::try_from(start).unwrap(),
        "retry is backed off"
    );
    assert!(state.last_error.unwrap().contains("upload"));
    assert!(
        worker.run_once().unwrap().is_none(),
        "not due again until the backoff passes"
    );

    let (status, sha, object_key, _) = last_run(&fx.store);
    assert_eq!(status, "failed");
    assert!(sha.is_none() && object_key.is_none());
    assert_eq!(
        fx.count("SELECT COUNT(*) FROM backups_runs WHERE status = 'ok'"),
        0
    );
    let alerts = fx.alerts.lock().unwrap();
    assert_eq!(alerts.len(), 1);
    assert_eq!(alerts[0].topic, ALERT_TOPIC);
    assert!(alerts[0].error.contains("connection refused"));
}

#[test]
fn unconfigured_plugin_refuses_to_run() {
    let handler = Backups::default().jobs().pop().unwrap();
    assert!((handler.run)("schedule").is_err());
}
