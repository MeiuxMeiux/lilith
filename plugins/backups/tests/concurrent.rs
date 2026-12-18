//! A backup runs while another thread keeps writing to the live database (WAL).

use crate::common;

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::thread;

use common::{bucket, Fixture};
use lilith_store::params;

#[test]
fn backup_runs_while_writes_continue() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    fx.insert(200);
    let runner = fx.runner(bucket(dir.path()));

    let stop = Arc::new(AtomicBool::new(false));
    let written = Arc::new(AtomicUsize::new(0));
    let writer = {
        let (store, stop, written) = (fx.store.clone(), Arc::clone(&stop), Arc::clone(&written));
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                store
                    .write(|c| c.execute("INSERT INTO demo_rows (body) VALUES (?1)", params!["w"]))
                    .unwrap();
                written.fetch_add(1, Ordering::Relaxed);
            }
        })
    };
    while written.load(Ordering::Relaxed) < 20 {
        thread::yield_now();
    }
    let before = written.load(Ordering::Relaxed);
    for i in 0..3 {
        runner
            .run(&format!("concurrent {i}"))
            .expect("backup during writes");
    }
    let during = written.load(Ordering::Relaxed);
    stop.store(true, Ordering::Relaxed);
    writer.join().unwrap();

    assert!(during > before, "writer made progress while backups ran");
    let ok = fx.count("SELECT COUNT(*) FROM backups_runs WHERE status = 'ok'");
    assert_eq!(ok, 3);
    assert!(fx.alerts.lock().unwrap().is_empty());
}
