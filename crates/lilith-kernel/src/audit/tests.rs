//! Audit log: chaining, append-only enforcement, concurrency.

use lilith_store::{migrate, params, Store};
use tempfile::TempDir;

use super::{append, migration, verify, Event, Verdict, GENESIS};

/// A migrated database file in a fresh temp dir (kept alive by the returned guard).
pub(super) fn fresh() -> (TempDir, std::path::PathBuf, Store) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("nocturne.sqlite");
    migrate::run(&path, &[migration().unwrap()]).unwrap();
    let store = Store::open(&path).unwrap();
    (dir, path, store)
}

pub(super) fn ev(i: usize) -> String {
    format!(r#"{{"post":"nocturne-{i}"}}"#)
}

pub(super) fn add(store: &Store, data: &str) -> super::Row {
    let e = Event {
        actor: "member:ada",
        action: "post.publish",
        target: "post",
        data,
    };
    append(store, e).unwrap()
}

#[test]
fn empty_log_is_intact_at_genesis() {
    let (_d, _p, s) = fresh();
    let head = GENESIS.to_string();
    assert_eq!(verify(&s).unwrap(), Verdict::Intact { rows: 0, head });
}

#[test]
fn appends_chain_and_verify() {
    let (_d, _p, s) = fresh();
    let a = add(&s, &ev(1));
    let b = add(&s, &ev(2));
    assert_eq!((a.seq, b.seq), (1, 2));
    assert_eq!(a.prev_hash, GENESIS);
    assert_eq!(b.prev_hash, a.hash);
    assert_eq!(super::row_hash(&b), b.hash);
    let head = b.hash.clone();
    assert_eq!(verify(&s).unwrap(), Verdict::Intact { rows: 2, head });
}

#[test]
fn triggers_refuse_update_delete_and_forks() {
    let (_d, _p, s) = fresh();
    let a = add(&s, &ev(1));
    let upd = s.write(|c| c.execute("UPDATE audit_log SET actor = 'x' WHERE seq = 1", []));
    assert!(upd.unwrap_err().to_string().contains("append-only"));
    let del = s.write(|c| c.execute("DELETE FROM audit_log WHERE seq = 1", []));
    assert!(del.unwrap_err().to_string().contains("append-only"));
    // A second row claiming the genesis parent (a fork) or skipping a seq is refused.
    for (seq, prev) in [(2, GENESIS), (3, a.hash.as_str())] {
        let ins = s.write(|c| {
            c.execute(
                "INSERT INTO audit_log VALUES (?1, 0, 'a', 'b', 'c', '{}', ?2, ?3)",
                params![seq, prev, format!("forged{seq}")],
            )
        });
        assert!(ins.unwrap_err().to_string().contains("extend the head"));
    }
    assert!(matches!(
        verify(&s).unwrap(),
        Verdict::Intact { rows: 1, .. }
    ));
}

#[test]
fn data_must_be_json() {
    let (_d, _p, s) = fresh();
    let e = Event {
        actor: "a",
        action: "b",
        target: "c",
        data: "not json",
    };
    assert!(append(&s, e).is_err());
}

#[test]
fn concurrent_appends_do_not_fork() {
    let (_d, _p, s) = fresh();
    let threads: Vec<_> = (0..8)
        .map(|t| {
            let s = s.clone();
            std::thread::spawn(move || {
                for i in 0..100 {
                    add(&s, &ev(t * 1000 + i));
                }
            })
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert!(matches!(
        verify(&s).unwrap(),
        Verdict::Intact { rows: 800, .. }
    ));
}
