//! DOGFOOD-05: a fresh database (no rows yet) gets no pre-migration snapshot, however
//! many migration runs a first boot makes; an upgrade of a database holding rows gets
//! exactly one, and existing snapshots are never removed. Temp dirs only.

use std::path::Path;

use lilith_store::migrate::{run, Migration};
use rusqlite::Connection;

fn m(plugin: &str, version: u32, sql: &str) -> Migration {
    Migration::new(plugin, version, sql).unwrap()
}

fn snapshots(dir: &Path) -> usize {
    std::fs::read_dir(dir)
        .unwrap()
        .filter(|e| {
            let name = e.as_ref().unwrap().file_name();
            name.to_string_lossy().ends_with(".snapshot")
        })
        .count()
}

#[test]
fn fresh_zero_upgrade_one() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    let posts = m(
        "nocturne",
        1,
        "CREATE TABLE nocturne_posts (id INTEGER PRIMARY KEY, title TEXT NOT NULL);",
    );
    // first boot: kernel, core and plugin runs, schema only
    let r1 = run(&db, std::slice::from_ref(&posts)).unwrap();
    assert!(r1.snapshot.is_none() && r1.applied.len() == 1);
    let mail = m(
        "nocturne-mail",
        1,
        "CREATE TABLE nocturne_mail_a (id INTEGER);",
    );
    let r2 = run(&db, &[mail]).unwrap();
    assert!(r2.snapshot.is_none() && r2.applied.len() == 1);
    let fts = m(
        "nocturne-find",
        1,
        "CREATE VIRTUAL TABLE nocturne_find_ix USING fts5(body);",
    );
    assert!(run(&db, &[fts]).unwrap().snapshot.is_none());
    // an empty FTS5 table's shadow rows are not user data
    let late = m(
        "nocturne-late",
        1,
        "CREATE TABLE nocturne_late_a (id INTEGER);",
    );
    assert!(run(&db, &[late]).unwrap().snapshot.is_none());
    assert_eq!(snapshots(dir.path()), 0, "fresh = 0 snapshots");

    // real data arrives, then an upgrade: one snapshot holding that data
    Connection::open(&db)
        .unwrap()
        .execute(
            "INSERT INTO nocturne_posts (title) VALUES ('first light')",
            [],
        )
        .unwrap();
    let tags = m("nocturne", 2, "CREATE TABLE nocturne_tags (id INTEGER);");
    let r = run(&db, &[posts.clone(), tags.clone()]).unwrap();
    let snap = r.snapshot.expect("upgrade snapshots");
    assert_eq!(snapshots(dir.path()), 1, "upgrade = 1 snapshot");
    let title: String = Connection::open(&snap)
        .unwrap()
        .query_row("SELECT title FROM nocturne_posts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(title, "first light");

    // nothing pending: no new snapshot, the old one kept
    assert!(run(&db, &[posts, tags]).unwrap().snapshot.is_none());
    assert!(snap.exists() && snapshots(dir.path()) == 1);
}

#[test]
fn rows_only_in_fts_still_snapshot() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    let fts = m(
        "nocturne-find",
        1,
        "CREATE VIRTUAL TABLE nocturne_find_ix USING fts5(body);",
    );
    run(&db, std::slice::from_ref(&fts)).unwrap();
    Connection::open(&db)
        .unwrap()
        .execute("INSERT INTO nocturne_find_ix (body) VALUES ('dusk')", [])
        .unwrap();
    let more = m(
        "nocturne-find",
        2,
        "CREATE TABLE nocturne_find_x (id INTEGER);",
    );
    assert!(run(&db, &[fts, more]).unwrap().snapshot.is_some());
    assert_eq!(snapshots(dir.path()), 1);
}

/// DOGFOOD-08: a first seed in one process. Core and plugin passes seed rows, and the
/// first boot writes its setup link, audit row and vault key in between: still 0
/// snapshots. A member row, then an upgrade: exactly 1.
#[test]
fn seeded_rows_are_not_data() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    let core = m(
        "kernel-core",
        1,
        "CREATE TABLE roles (name TEXT); INSERT INTO roles VALUES ('owner'), ('member');
         CREATE TABLE members (id INTEGER); CREATE TABLE setup_links (t TEXT);
         CREATE TABLE audit_log (e TEXT); CREATE TABLE vault_keys (k BLOB);",
    );
    assert!(run(&db, &[core]).unwrap().snapshot.is_none());
    let boot = "INSERT INTO setup_links VALUES ('t'); INSERT INTO audit_log VALUES ('boot');
                INSERT INTO vault_keys VALUES (x'00');";
    Connection::open(&db).unwrap().execute_batch(boot).unwrap();
    let plugin = m(
        "nocturne-pages",
        1,
        "CREATE TABLE nocturne_pages_settings (k TEXT); \
         INSERT INTO nocturne_pages_settings VALUES ('theme');",
    );
    assert!(run(&db, &[plugin]).unwrap().snapshot.is_none());
    assert_eq!(snapshots(dir.path()), 0, "first seed = 0 snapshots");

    let member = "INSERT INTO members VALUES (1)";
    Connection::open(&db).unwrap().execute(member, []).unwrap();
    let up = m(
        "nocturne-mail",
        2,
        "CREATE TABLE nocturne_mail_r (id INTEGER);",
    );
    assert!(run(&db, &[up]).unwrap().snapshot.is_some());
    // no longer fresh: the next upgrade snapshots on any row, as a new process would
    let up2 = m(
        "nocturne-mail",
        3,
        "CREATE TABLE nocturne_mail_s (id INTEGER);",
    );
    assert!(run(&db, &[up2]).unwrap().snapshot.is_some());
    assert_eq!(snapshots(dir.path()), 2, "each upgrade with a member = 1");
}
