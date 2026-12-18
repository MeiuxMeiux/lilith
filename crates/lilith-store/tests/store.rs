//! Store policy tests. Temp dirs and in-memory databases only (AGENTS.md no-wipe rule).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;

use lilith_store::{soft, Error, Store, Ulid};

const SCHEMA: &str = "CREATE TABLE posts (
    id TEXT PRIMARY KEY, title TEXT NOT NULL, n INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    updated_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ','now')),
    deleted_at TEXT)";

fn file_store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("nocturne.sqlite")).unwrap();
    store.write(|c| c.execute(SCHEMA, [])).unwrap();
    (dir, store)
}

fn insert(store: &Store, title: &str) -> Ulid {
    let id = Ulid::new();
    store
        .write(|c| c.execute("INSERT INTO posts(id, title) VALUES (?1, ?2)", (id, title)))
        .unwrap();
    id
}

#[test]
fn connection_policy_is_applied() {
    let (_dir, store) = file_store();
    assert_eq!(store.pragma("journal_mode").unwrap(), "wal");
    assert_eq!(store.pragma("foreign_keys").unwrap(), "1");
    assert_eq!(store.pragma("busy_timeout").unwrap(), "5000");
}

#[test]
fn concurrent_writers_and_readers() {
    let (_dir, store) = file_store();
    let id = insert(&store, "Nocturne launch notes");
    let done = Arc::new(AtomicBool::new(false));
    let writers: Vec<_> = (0..4)
        .map(|_| {
            let s = store.clone();
            thread::spawn(move || {
                for _ in 0..50 {
                    s.write(|c| c.execute("UPDATE posts SET n = n + 1 WHERE id = ?1", [id]))
                        .unwrap();
                }
            })
        })
        .collect();
    let readers: Vec<_> = (0..3)
        .map(|_| {
            let (s, done) = (store.clone(), done.clone());
            thread::spawn(move || {
                let mut last = 0i64;
                while !done.load(Ordering::Relaxed) {
                    let (n,): (i64,) = s
                        .read(|c| c.one("SELECT n FROM posts WHERE id = ?1", [id]))
                        .unwrap();
                    assert!(n >= last, "reads never go backwards");
                    last = n;
                }
            })
        })
        .collect();
    writers.into_iter().for_each(|w| w.join().unwrap());
    done.store(true, Ordering::Relaxed);
    readers.into_iter().for_each(|r| r.join().unwrap());
    let (n,): (i64,) = store
        .read(|c| c.one("SELECT n FROM posts WHERE id = ?1", [id]))
        .unwrap();
    assert_eq!(n, 200);
}

#[test]
fn foreign_keys_are_enforced() {
    let store = Store::memory("fk").unwrap();
    store
        .write(|c| {
            c.execute("CREATE TABLE areas (id TEXT PRIMARY KEY)", [])?;
            c.execute("CREATE TABLE threads (id TEXT PRIMARY KEY, area TEXT NOT NULL REFERENCES areas(id))", [])
        })
        .unwrap();
    let err = store.write(|c| c.execute("INSERT INTO threads VALUES ('t1', 'missing')", []));
    assert!(matches!(err, Err(Error::Sqlite(_))));
}

#[test]
fn failed_write_rolls_back() {
    let (_dir, store) = file_store();
    let res: lilith_store::Result<()> = store.write(|c| {
        c.execute(
            "INSERT INTO posts(id, title) VALUES (?1, 'draft')",
            [Ulid::new()],
        )?;
        Err(Error::NotFound)
    });
    assert!(res.is_err());
    let rows: Vec<(String,)> = store
        .read(|c| c.all("SELECT title FROM posts", []))
        .unwrap();
    assert!(rows.is_empty());
}

#[test]
fn reads_refuse_writes_and_guard_refuses_wipes() {
    let (_dir, store) = file_store();
    let id = insert(&store, "keep me");
    let r = store.read(|c| c.execute("UPDATE posts SET n = 1 WHERE id = ?1", [id]));
    assert!(matches!(r, Err(Error::Refused(_))));
    let r = store.read(|c| c.all::<(i64,)>("UPDATE posts SET n = 1 RETURNING n", []));
    assert!(matches!(r, Err(Error::Refused(_))));
    let r = store.write(|c| c.execute("DELETE FROM posts AS p", []));
    assert!(matches!(r, Err(Error::Refused(_))));
    let r = store.write(|c| c.execute("VACUUM", []));
    assert!(matches!(r, Err(Error::Refused(_))));
    let n: Vec<(String,)> = store.read(|c| c.all("SELECT id FROM posts", [])).unwrap();
    assert_eq!(n.len(), 1);
}

#[test]
fn soft_delete_and_restore() {
    let (_dir, store) = file_store();
    let id = insert(&store, "Nocturne changelog");
    store.write(|c| soft::delete(c, "posts", id)).unwrap();
    assert!(store.read(|c| soft::is_deleted(c, "posts", id)).unwrap());
    assert!(matches!(
        store.write(|c| soft::delete(c, "posts", id)),
        Err(Error::NotFound)
    ));
    store.write(|c| soft::restore(c, "posts", id)).unwrap();
    assert!(!store.read(|c| soft::is_deleted(c, "posts", id)).unwrap());
    let bad = store.write(|c| soft::delete(c, "posts; --", id));
    assert!(matches!(bad, Err(Error::BadIdent(_))));
    let (got,): (Ulid,) = store.read(|c| c.one("SELECT id FROM posts", [])).unwrap();
    assert_eq!(got, id);
}
