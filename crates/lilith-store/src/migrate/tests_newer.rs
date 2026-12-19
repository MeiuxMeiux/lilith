//! HEARTH-09a: an older build refuses a database a newer build migrated. Temp dirs only.

use rusqlite::Connection;

use super::{run, Error, Migration, EXIT_GUARD};

const POSTS: &str = "CREATE TABLE nocturne_posts (id INTEGER PRIMARY KEY, title TEXT NOT NULL);";
const BODY: &str = "ALTER TABLE nocturne_posts ADD COLUMN body TEXT;";

fn m(plugin: &str, version: u32, sql: &str) -> Migration {
    Migration::new(plugin, version, sql).unwrap()
}

#[test]
fn old_build_refuses_newer_schema() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    run(&db, &[m("nocturne", 1, POSTS), m("nocturne", 2, BODY)]).unwrap();
    let before = std::fs::read(&db).unwrap();
    let err = run(&db, &[m("nocturne", 1, POSTS)]).unwrap_err();
    assert!(
        matches!(err, Error::Newer { ref plugin, applied: 2, known: 1 } if plugin == "nocturne"),
        "{err:?}"
    );
    assert_eq!(err.exit_code(), EXIT_GUARD);
    let msg = err.to_string();
    assert!(msg.contains("newer Lilith") && msg.contains("NEW"), "{msg}");
    assert_eq!(
        std::fs::read(&db).unwrap(),
        before,
        "refusal writes nothing"
    );
}

#[test]
fn same_or_newer_build_and_other_plugins_pass() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    run(&db, &[m("nocturne", 1, POSTS), m("nocturne", 2, BODY)]).unwrap();
    let tags = "CREATE TABLE tags_items (id INTEGER PRIMARY KEY);";
    // Another plugin's own run does not see nocturne's rows as its business.
    run(&db, &[m("tags", 1, tags)]).unwrap();
    // The same build again, and a newer one, both pass.
    run(&db, &[m("nocturne", 1, POSTS), m("nocturne", 2, BODY)]).unwrap();
    let r = run(
        &db,
        &[
            m("nocturne", 1, POSTS),
            m("nocturne", 2, BODY),
            m(
                "nocturne",
                3,
                "CREATE INDEX nocturne_posts_t ON nocturne_posts (title);",
            ),
        ],
    )
    .unwrap();
    assert_eq!(r.applied, vec![("nocturne".into(), 3)]);
}

#[test]
fn database_without_migrations_table_passes() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    Connection::open(&db)
        .unwrap()
        .execute_batch("CREATE TABLE loose (id INTEGER);")
        .unwrap();
    run(&db, &[m("nocturne", 1, POSTS)]).unwrap();
}
