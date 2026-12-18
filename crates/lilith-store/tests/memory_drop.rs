//! Dropping the last clone of a Store frees its pool threads (no per-store leak).
#![cfg(target_os = "linux")]

use std::time::{Duration, Instant};

use lilith_store::Store;

fn threads() -> usize {
    std::fs::read_dir("/proc/self/task").unwrap().count()
}

/// Wait briefly for exiting worker threads to be reaped by the kernel.
fn settle(limit: usize) -> usize {
    let end = Instant::now() + Duration::from_secs(5);
    loop {
        let n = threads();
        if n <= limit || Instant::now() > end {
            return n;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn memory_stores_drop_their_threads() {
    let s = Store::memory("warm").unwrap();
    drop(s);
    std::thread::sleep(Duration::from_millis(100));
    let before = threads();
    for i in 0..1000 {
        let s = Store::memory("drop").unwrap();
        let c = s.clone();
        assert_eq!(c.pragma("foreign_keys").unwrap(), "1", "store {i}");
        drop((s, c));
    }
    // Other test threads may come and go; allow a little slack, not 3 per store.
    let after = settle(before + 4);
    assert!(after <= before + 4, "threads grew {before} -> {after}");
}

#[test]
fn file_stores_drop_their_threads() {
    let dir = std::env::temp_dir().join(format!("lilith-drop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let before = threads();
    for i in 0..200 {
        let s = Store::open(dir.join(format!("s{i}.db"))).unwrap();
        assert_eq!(s.pragma("journal_mode").unwrap(), "wal");
    }
    let after = settle(before + 4);
    assert!(after <= before + 4, "threads grew {before} -> {after}");
}
