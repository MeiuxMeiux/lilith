//! Runner tests: temp dirs only, never the real data dir.

use rusqlite::{Connection, OpenFlags};

use super::{run, Error, Migration, EXIT_GUARD};

const POSTS: &str = "CREATE TABLE nocturne_posts (id INTEGER PRIMARY KEY, title TEXT NOT NULL);";

fn m(version: u32, sql: &str) -> Migration {
    Migration::new("nocturne", version, sql).unwrap()
}

#[test]
fn bad_ids_and_order() {
    assert!(Migration::new("Nocturne", 1, POSTS).is_err());
    assert!(Migration::new("nocturne", 0, POSTS).is_err());
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    let err = run(&db, &[m(2, POSTS), m(1, POSTS)]).unwrap_err();
    assert_eq!(err.exit_code(), 1);
}

#[test]
fn applies_once_and_tracks() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    let set = [
        m(1, POSTS),
        m(2, "ALTER TABLE nocturne_posts ADD COLUMN body TEXT;"),
    ];
    let r = run(&db, &set).unwrap();
    assert_eq!(
        r.applied,
        vec![("nocturne".into(), 1), ("nocturne".into(), 2)]
    );
    let again = run(&db, &set).unwrap();
    assert!(again.applied.is_empty() && again.snapshot.is_none());
    let c = Connection::open(&db).unwrap();
    let n: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM _migrations WHERE plugin = 'nocturne'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 2);
    // back-filling a version older than an applied one is refused
    let mail = |v, sql: &str| Migration::new("nocturne-mail", v, sql).unwrap();
    let (a, b) = (
        "CREATE TABLE mail_a (id INTEGER);",
        "CREATE TABLE mail_b (id INTEGER);",
    );
    run(&db, &[mail(1, a), mail(3, b)]).unwrap();
    let err = run(&db, &[mail(1, a), mail(2, POSTS), mail(3, b)]).unwrap_err();
    assert!(matches!(err, Error::Invalid(_)), "{err}");
}

#[test]
fn changed_checksum_refused() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    run(&db, &[m(1, POSTS)]).unwrap();
    let edited = m(
        1,
        "CREATE TABLE nocturne_posts (id INTEGER PRIMARY KEY, body TEXT);",
    );
    assert_ne!(edited.checksum(), m(1, POSTS).checksum());
    let err = run(
        &db,
        &[edited, m(2, "CREATE TABLE nocturne_tags (id INTEGER);")],
    )
    .unwrap_err();
    assert!(matches!(err, Error::Checksum { version: 1, .. }), "{err}");
    assert_eq!(err.exit_code(), EXIT_GUARD);
    let c = Connection::open(&db).unwrap();
    let tags: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'nocturne_tags'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tags, 0, "nothing applied after a refusal");
}

#[test]
fn snapshot_is_new_file_and_opens() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    run(&db, &[m(1, POSTS)]).unwrap();
    Connection::open(&db)
        .unwrap()
        .execute(
            "INSERT INTO nocturne_posts (title) VALUES ('first light')",
            [],
        )
        .unwrap();
    let r = run(
        &db,
        &[
            m(1, POSTS),
            m(2, "CREATE TABLE nocturne_tags (id INTEGER);"),
        ],
    )
    .unwrap();
    let snap = r.snapshot.expect("snapshot taken");
    assert_eq!(snap.parent(), db.parent());
    assert_ne!(snap, db);
    let ro = Connection::open_with_flags(&snap, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let title: String = ro
        .query_row("SELECT title FROM nocturne_posts", [], |r| r.get(0))
        .unwrap();
    assert_eq!(title, "first light");
    let tags: i64 = ro
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE name = 'nocturne_tags'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(tags, 0, "snapshot is the pre-migration state");
    // a second run makes another file and keeps the first
    let r2 = run(&db, &[m(3, "CREATE TABLE nocturne_marks (id INTEGER);")]).unwrap();
    let snap2 = r2.snapshot.unwrap();
    assert_ne!(snap2, snap);
    assert!(snap.exists() && snap2.exists());
}
