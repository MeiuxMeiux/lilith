//! LILITH-W7-01: a plugin migration may create its own FTS5 index (external content
//! over its own table, kept in step by own triggers); a foreign-named or non-FTS5
//! virtual table is still refused by the wall.

use std::path::PathBuf;

use super::{FileMigrator, Migrator, Step};

fn rig() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("nocturne.sqlite");
    let c = rusqlite::Connection::open(&db).unwrap();
    c.execute_batch("CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT);")
        .unwrap();
    (d, db)
}

fn apply(sql: &'static str) -> Result<PathBuf, String> {
    let (d, db) = rig();
    let steps = [Step::new("x", 1, sql).unwrap()];
    FileMigrator(db.clone())
        .apply(&steps)
        .map_err(|e| e.to_string())?;
    std::mem::forget(d);
    Ok(db)
}

const OWN: &str = "CREATE TABLE IF NOT EXISTS x_items (seq INTEGER PRIMARY KEY, body TEXT);
CREATE VIRTUAL TABLE IF NOT EXISTS x_fts USING fts5(body, content = 'x_items', content_rowid = 'seq');
CREATE TRIGGER IF NOT EXISTS x_items_ai AFTER INSERT ON x_items BEGIN
  INSERT INTO x_fts (rowid, body) VALUES (new.seq, new.body);
END;";

#[test]
fn own_fts5_index_is_allowed_and_works() {
    let db = apply(OWN).expect("own fts5");
    let c = rusqlite::Connection::open(&db).unwrap();
    c.execute("INSERT INTO x_items (body) VALUES ('nocturne lantern')", [])
        .unwrap();
    let q = "SELECT count(*) FROM x_fts WHERE x_fts = 'lantern'";
    let n: i64 = c.query_row(q, [], |r| r.get(0)).unwrap();
    assert_eq!(n, 1);
}

#[test]
fn foreign_or_non_fts5_virtual_tables_are_refused() {
    for sql in [
        "CREATE VIRTUAL TABLE users_fts USING fts5(email);",
        "CREATE VIRTUAL TABLE x_rtree USING rtree(id, a, b);",
    ] {
        let err = apply(sql).expect_err(sql);
        assert!(err.contains("plugin wall"), "{sql}: {err}");
    }
}

#[test]
fn a_foreign_content_table_is_refused() {
    for sql in [
        "CREATE VIRTUAL TABLE x_f USING fts5(email, content='users', content_rowid='id');",
        "CREATE VIRTUAL TABLE x_g USING fts5(email, content=\"users\");",
        "CREATE VIRTUAL TABLE x_h USING fts5(email, content=users);",
    ] {
        let err = apply(sql).expect_err(sql);
        assert!(err.contains("content="), "{sql}: {err}");
    }
    apply("CREATE VIRTUAL TABLE x_c USING fts5(body, content='');").expect("contentless");
}

/// Review F3: FTS5 merges and `rebuild` delete from their own shadow tables.
#[test]
fn an_index_rebuild_over_a_megabyte_passes_in_a_migration() {
    let sql = "CREATE TABLE x_items (seq INTEGER PRIMARY KEY, body TEXT);
WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < 1500)
  INSERT INTO x_items (body) SELECT replace(printf('%800d', i), ' ', 'a ') || i FROM n;
CREATE VIRTUAL TABLE x_fts USING fts5(body, content = 'x_items', content_rowid = 'seq');
INSERT INTO x_fts (x_fts) VALUES ('rebuild');";
    let db = apply(sql).expect("rebuild in a migration");
    let c = rusqlite::Connection::open(&db).unwrap();
    let q = "SELECT sum(length(block)) FROM x_fts_data";
    let bytes: i64 = c.query_row(q, [], |r| r.get(0)).unwrap();
    assert!(bytes > 1_000_000, "index is {bytes} bytes");
}

/// Review F6: `USING FTS5` is the same module (SQLite matches module names without case);
/// the content= probe still applies.
#[test]
fn upper_case_fts5_is_the_same_module() {
    apply("CREATE VIRTUAL TABLE x_u USING FTS5(body);").expect("USING FTS5");
    let err = apply("CREATE VIRTUAL TABLE x_v USING Fts5(email, content='users');")
        .expect_err("foreign content, mixed case");
    assert!(err.contains("content="), "{err}");
}

/// Review F7: bm25, highlight and snippet run under the runtime wall on an own index.
#[test]
fn fts5_helpers_run_under_the_wall() {
    let db = apply(OWN).expect("own fts5");
    let store = lilith_store::Store::open(&db).unwrap();
    let h = lilith_store::PluginStore::new(store, "x_").unwrap();
    h.write(|c| {
        c.execute(
            "INSERT INTO x_items (body) VALUES ('nocturne lantern at dusk')",
            (),
        )
        .map(|_| ())
    })
    .unwrap();
    let q = "SELECT highlight(x_fts, 0, '[', ']'), snippet(x_fts, 0, '[', ']', '..', 4),
             bm25(x_fts) < 0 FROM x_fts WHERE x_fts = 'lantern'";
    let (hl, sn, ranked): (String, String, bool) = h.read(|c| c.one(q, ())).unwrap();
    assert_eq!(hl, "nocturne [lantern] at dusk");
    assert!(sn.contains("[lantern]"), "{sn}");
    assert!(ranked);
}
