//! Queue tests: restart, idempotency, backoff, dead state, lease takeover.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use lilith_store::Store;

use super::*;

pub(super) fn setup(dir: &tempfile::TempDir, cfg: QueueConfig) -> (Queue, ManualClock) {
    let db = dir.path().join("nocturne.db");
    migrate(&db).unwrap();
    let clock = ManualClock::at(1_000_000);
    let q = Queue::new(Store::open(&db).unwrap(), Arc::new(clock.clone()), cfg);
    (q, clock)
}

#[test]
fn job_survives_restart() {
    let dir = tempfile::tempdir().unwrap();
    let (q, _) = setup(&dir, QueueConfig::default());
    let e = q
        .enqueue("mail.send", r#"{"to":"reader"}"#, None, 3)
        .unwrap();
    drop(q);
    let (q, _) = setup(&dir, QueueConfig::default());
    let seen = Arc::new(AtomicUsize::new(0));
    let s = seen.clone();
    let w = Worker::new(q.clone()).on("mail.send", move |j| {
        assert_eq!(j.payload, r#"{"to":"reader"}"#);
        s.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    assert_eq!(w.drain().unwrap(), 1);
    assert_eq!(seen.load(Ordering::SeqCst), 1);
    assert_eq!(q.state(&e.id).unwrap().unwrap().status, "done");
}

#[test]
fn duplicate_idempotency_key_runs_once() {
    let dir = tempfile::tempdir().unwrap();
    let (q, _) = setup(&dir, QueueConfig::default());
    let a = q.enqueue("mail.send", "{}", Some("welcome-42"), 3).unwrap();
    let b = q.enqueue("mail.send", "{}", Some("welcome-42"), 3).unwrap();
    assert!(a.inserted && !b.inserted);
    assert_eq!(a.id, b.id);
    let other = q
        .enqueue("mail.digest", "{}", Some("welcome-42"), 3)
        .unwrap();
    assert!(other.inserted, "keys are unique per kind");
    let runs = Arc::new(AtomicUsize::new(0));
    let r = runs.clone();
    let w = Worker::new(q).on("mail.send", move |_| {
        r.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    w.on("mail.digest", |_| Ok(())).drain().unwrap();
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[test]
fn failing_job_backs_off_then_goes_dead() {
    let dir = tempfile::tempdir().unwrap();
    let (q, clock) = setup(&dir, QueueConfig::default());
    let e = q.enqueue("render", "{}", None, 3).unwrap();
    let w = Worker::new(q.clone()).on("render", |_| Err("printer on fire".into()));
    let ran = w.run_once().unwrap().unwrap();
    assert!(!ran.ok && ran.recorded);
    let s = q.state(&e.id).unwrap().unwrap();
    assert_eq!((s.status.as_str(), s.attempts), ("queued", 1));
    assert_eq!(s.last_error.as_deref(), Some("printer on fire"));
    assert!(s.run_at > 1_000_000, "backed off");
    assert!(w.run_once().unwrap().is_none(), "not due yet");
    let mut last_delay = 0;
    for attempt in 2..=3 {
        let s = q.state(&e.id).unwrap().unwrap();
        let delay = u64::try_from(s.run_at).unwrap() - clock.now_ms();
        assert!(delay >= last_delay, "delay grows");
        last_delay = delay;
        clock.advance(delay);
        w.run_once().unwrap().unwrap();
        assert_eq!(q.state(&e.id).unwrap().unwrap().attempts, attempt);
    }
    let s = q.state(&e.id).unwrap().unwrap();
    assert_eq!(s.status, "dead", "kept as a status, not deleted");
    clock.advance(10 * 60 * 60 * 1_000);
    assert!(w.run_once().unwrap().is_none());
}

#[test]
fn backoff_is_exponential_with_bounded_jitter() {
    let b = Backoff {
        base_ms: 1_000,
        max_ms: 8_000,
    };
    for (attempt, d) in [
        (1u32, 1_000u64),
        (2, 2_000),
        (3, 4_000),
        (4, 8_000),
        (9, 8_000),
    ] {
        let got = b.delay_ms("01JOB", attempt);
        assert!((d / 2..=d).contains(&got), "attempt {attempt}: {got}");
    }
    assert_eq!(b.delay_ms("01JOB", 2), b.delay_ms("01JOB", 2));
}

#[test]
fn crashed_worker_lease_expires_and_job_is_retried() {
    let dir = tempfile::tempdir().unwrap();
    let cfg = QueueConfig {
        lease_ms: 30_000,
        ..QueueConfig::default()
    };
    let (q, clock) = setup(&dir, cfg);
    let e = q.enqueue("index", "{}", None, 2).unwrap();
    let first = q.claim().unwrap().unwrap();
    assert!(q.claim().unwrap().is_none(), "leased");
    clock.advance(30_000);
    let second = q.claim().unwrap().unwrap();
    assert_eq!((second.id.as_str(), second.attempts), (e.id.as_str(), 2));
    assert!(!q.complete(&first).unwrap(), "stale lease is fenced");
    clock.advance(30_000);
    assert!(q.claim().unwrap().is_none());
    let s = q.state(&e.id).unwrap().unwrap();
    assert_eq!(s.status, "dead");
    assert_eq!(s.last_error.as_deref(), Some("lease expired"));
}

#[test]
fn bad_input_and_unknown_kind() {
    let dir = tempfile::tempdir().unwrap();
    let (q, _) = setup(&dir, QueueConfig::default());
    assert!(q.enqueue("", "{}", None, 3).is_err());
    assert!(q.enqueue("x", "{}", None, 0).is_err());
    let e = q.enqueue("orphan", "{}", None, 1).unwrap();
    assert!(!Worker::new(q.clone()).run_once().unwrap().unwrap().ok);
    let s = q.state(&e.id).unwrap().unwrap();
    assert_eq!(s.status, "dead");
    assert!(s.last_error.unwrap().contains("no handler"));
}
