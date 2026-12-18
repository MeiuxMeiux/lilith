//! Per-kind concurrency under real threads (no sleeps: yield only).

use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Barrier};

use super::tests::setup;
use super::*;

#[test]
fn claims_stop_at_the_kind_limit() {
    let dir = tempfile::tempdir().unwrap();
    let limits = HashMap::from([("mail.send".to_string(), 2)]);
    let (q, _) = setup(
        &dir,
        QueueConfig {
            limits,
            ..QueueConfig::default()
        },
    );
    for _ in 0..5 {
        q.enqueue("mail.send", "{}", None, 3).unwrap();
    }
    q.enqueue("thumb", "{}", None, 3).unwrap();
    let kinds: Vec<String> = std::iter::from_fn(|| q.claim().unwrap())
        .map(|j| j.kind)
        .collect();
    assert_eq!(kinds.iter().filter(|k| *k == "mail.send").count(), 2);
    assert!(
        kinds.contains(&"thumb".to_string()),
        "other kinds are not starved"
    );
}

#[test]
fn per_kind_concurrency_holds_across_threads() {
    const THREADS: usize = 8;
    const JOBS: usize = 40;
    let dir = tempfile::tempdir().unwrap();
    let limits = HashMap::from([("mail.send".to_string(), 2)]);
    let (q, _) = setup(
        &dir,
        QueueConfig {
            limits,
            ..QueueConfig::default()
        },
    );
    for i in 0..JOBS {
        q.enqueue("mail.send", &format!("{{\"n\":{i}}}"), None, 3)
            .unwrap();
    }
    let (live, peak, done) = (
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
        Arc::new(AtomicUsize::new(0)),
    );
    let (l, p, d) = (live.clone(), peak.clone(), done.clone());
    let w = Worker::new(q).on("mail.send", move |_| {
        let now = l.fetch_add(1, Ordering::SeqCst) + 1;
        p.fetch_max(now, Ordering::SeqCst);
        for _ in 0..200 {
            std::thread::yield_now();
        }
        l.fetch_sub(1, Ordering::SeqCst);
        d.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let gate = Arc::new(Barrier::new(THREADS));
    let handles: Vec<_> = (0..THREADS)
        .map(|_| {
            let (w, gate, done) = (w.clone(), gate.clone(), done.clone());
            std::thread::spawn(move || {
                gate.wait();
                while done.load(Ordering::SeqCst) < JOBS {
                    if w.run_once().unwrap().is_none() {
                        std::thread::yield_now();
                    }
                }
            })
        })
        .collect();
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(done.load(Ordering::SeqCst), JOBS);
    let peak = peak.load(Ordering::SeqCst);
    assert!((1..=2).contains(&peak), "peak {peak} exceeds the limit");
}

#[test]
fn held_kind_stays_queued_until_released() {
    let dir = tempfile::tempdir().unwrap();
    let (q, _) = setup(&dir, QueueConfig::default());
    let id = q.enqueue("pub.tick", "{}", None, 3).unwrap().id;
    let other = q.enqueue("ghost.kind", "{}", None, 3).unwrap().id;
    let ran = Arc::new(AtomicUsize::new(0));
    let r = ran.clone();
    // Disabled: no handler, kind held. Not installed (ghost.kind): fails as before.
    let disabled = Worker::new(q.clone()).hold(["pub.tick".to_string()]);
    assert_eq!(disabled.drain().unwrap(), 1);
    let st = q.state(&id).unwrap().unwrap();
    assert_eq!((st.status.as_str(), st.attempts), ("queued", 0));
    assert_eq!(st.last_error, None);
    let ghost = q.state(&other).unwrap().unwrap();
    assert_eq!(
        ghost.attempts, 1,
        "an unheld unknown kind still burns an attempt"
    );
    // Re-enabled: handler back, no hold; the job runs normally.
    let enabled = Worker::new(q.clone()).on("pub.tick", move |_| {
        r.fetch_add(1, Ordering::SeqCst);
        Ok(())
    });
    let first = enabled.run_once().unwrap().unwrap();
    assert_eq!((first.id.as_str(), first.ok), (id.as_str(), true));
    assert_eq!(ran.load(Ordering::SeqCst), 1);
    let st = q.state(&id).unwrap().unwrap();
    assert_eq!((st.status.as_str(), st.attempts), ("done", 1));
}
