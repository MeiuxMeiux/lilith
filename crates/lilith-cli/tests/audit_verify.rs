//! DOGFOOD-12: `lilith audit verify --data <dir>` on temp product data dirs only.
//! Intact chain = 0, a tampered row = exit 6 naming it, empty log = 0 with "0 rows", and the
//! database file bytes are identical before and after every verify (read-only open).

use lilith_kernel::audit::{self, Event};
use lilith_store::{migrate, Store};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// A temp data dir with `db/lilith.sqlite` holding the audit table and `n` rows. The store
/// is dropped before returning, so the WAL is checkpointed into the main file.
fn product(n: usize) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let db = tmp.path().join("db").join("lilith.sqlite");
    std::fs::create_dir_all(db.parent().expect("db dir")).expect("mkdir");
    migrate::run(&db, &[audit::migration().expect("migration")]).expect("migrate");
    let store = Store::open(&db).expect("open");
    for i in 0..n {
        let actor = format!("nocturne-admin-{i}");
        let ev = Event {
            actor: &actor,
            action: "post.publish",
            target: "post:1",
            data: "{}",
        };
        audit::append(&store, ev).expect("append");
    }
    drop(store);
    settled(&db);
    (tmp, db)
}

/// Wait (<= 5 s) for the WAL to fold into the main file: the checkpoint lands when the
/// last pooled connection closes, which can trail `drop(store)` under load.
fn settled(db: &std::path::Path) {
    let wal = db.with_extension("sqlite-wal");
    for _ in 0..100 {
        if !wal.exists() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

/// `lilith audit verify --data <dir> [--json]`: (exit, stdout).
fn verify(dir: &Path, json: bool) -> (i32, String) {
    let mut args = vec!["audit", "verify", "--data", dir.to_str().expect("utf8")];
    if json {
        args.push("--json");
    }
    let out = Command::new(env!("CARGO_BIN_EXE_lilith"))
        .args(&args)
        .output()
        .expect("run");
    let s = String::from_utf8_lossy(&out.stdout).to_string();
    (out.status.code().unwrap_or(-1), s)
}

fn envelope(dir: &Path) -> (i32, Value) {
    let (code, out) = verify(dir, true);
    (code, serde_json::from_str(&out).expect("json envelope"))
}

#[test]
fn intact_chain_exits_zero_with_rows_and_head() {
    let (tmp, db) = product(3);
    let before = std::fs::read(&db).expect("read");
    let (code, v) = envelope(tmp.path());
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["schema"], "lilith.cli/audit-verify@1");
    assert_eq!(v["data"]["rows"], 3);
    assert_eq!(v["data"]["head"].as_str().expect("head").len(), 64);
    let (code, text) = verify(tmp.path(), false);
    assert_eq!(code, 0);
    assert!(text.contains("3 rows checked, head "), "{text}");
    assert_eq!(
        std::fs::read(&db).expect("read"),
        before,
        "verify changed the db"
    );
}

#[test]
fn empty_log_exits_zero_with_zero_rows() {
    let (tmp, db) = product(0);
    let before = std::fs::read(&db).expect("read");
    let (code, text) = verify(tmp.path(), false);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("0 rows checked, head "), "{text}");
    assert!(text.contains(audit::GENESIS), "{text}");
    assert_eq!(std::fs::read(&db).expect("read"), before);
}

#[test]
fn tampered_row_exits_nonzero_naming_the_row() {
    let (tmp, db) = product(3);
    // Edit row 2 on disk, past the append-only triggers (same length: page layout holds).
    let mut bytes = std::fs::read(&db).expect("read");
    let at = bytes
        .windows(16)
        .position(|w| w == b"nocturne-admin-1")
        .expect("row 2 actor on disk");
    bytes[at + 15] = b'X';
    std::fs::write(&db, &bytes).expect("tamper");
    let (code, v) = envelope(tmp.path());
    assert_eq!(code, 6, "{v}");
    assert_eq!(v["ok"], false);
    assert_eq!(v["error"]["code"], "conflict");
    assert_eq!(v["data"]["seq"], 2);
    assert!(
        v["error"]["message"]
            .as_str()
            .expect("msg")
            .contains("row 2"),
        "{v}"
    );
    let (code, text) = verify(tmp.path(), false);
    assert_eq!(code, 6);
    assert!(text.contains("first bad row 2"), "{text}");
    assert_eq!(
        std::fs::read(&db).expect("read"),
        bytes,
        "verify rewrote the db"
    );
}

#[test]
fn missing_db_is_usage_and_creates_nothing() {
    let tmp = tempfile::tempdir().expect("tempdir");
    let (code, v) = envelope(tmp.path());
    assert_eq!(code, 2, "{v}");
    assert_eq!(v["error"]["code"], "usage");
    assert!(!tmp.path().join("db").exists(), "verify created the db dir");
}
