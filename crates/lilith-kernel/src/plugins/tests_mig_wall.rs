//! BETA-PL-02 (SECURITY-REVIEW-1 P7): plugin migrations run under the store authorizer
//! armed for the plugin's prefix. Steps go straight to `FileMigrator` (lint only, no
//! `owned::check` first pass), so every refusal here is the wall's.

use std::path::{Path, PathBuf};

use super::{FileMigrator, Migrator, Step};

/// A fresh temp db with a core `users` table and a second plugin's table.
fn rig() -> (tempfile::TempDir, PathBuf) {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("nocturne.sqlite");
    let c = rusqlite::Connection::open(&db).unwrap();
    c.execute_batch(
        "CREATE TABLE users (id INTEGER PRIMARY KEY, email TEXT);
         INSERT INTO users (email) VALUES ('owner@nocturne.test');
         CREATE TABLE other_notes (id INTEGER PRIMARY KEY, body TEXT);",
    )
    .unwrap();
    (d, db)
}

const BASE: &str = "CREATE TABLE IF NOT EXISTS x_a (id INTEGER PRIMARY KEY, v TEXT);
CREATE TABLE IF NOT EXISTS x_copy (id INTEGER, v TEXT, uid INTEGER, email TEXT);";

/// Apply `x` v1 (BASE) then v2 (`sql`); the v2 outcome as an error string.
fn try_v2(db: &Path, sql: &'static str) -> Result<(), String> {
    let steps = [Step::new("x", 1, BASE), Step::new("x", 2, sql)].map(Result::unwrap);
    let out = FileMigrator(db.to_path_buf()).apply(&steps);
    out.map_err(|e| e.to_string())
}

fn assert_refused(sql: &'static str, what: &str) {
    let (_d, db) = rig();
    let err = try_v2(&db, sql).expect_err(what);
    assert!(err.contains("plugin wall"), "{what}: {err}");
    let q = "SELECT count(*) FROM sqlite_master WHERE name GLOB 'x_*'";
    let c = rusqlite::Connection::open(&db).unwrap();
    let applied: i64 = c.query_row(q, [], |r| r.get(0)).unwrap();
    assert_eq!(applied, 0, "{what}: nothing of the plugin's commits");
}

#[test]
fn comma_slip_is_refused() {
    assert_refused("INSERT INTO x_copy SELECT * FROM x_a, users;", "comma slip");
}

#[test]
fn trigger_body_on_a_foreign_table_is_refused_at_create() {
    let sql = "CREATE TRIGGER x_a_leak AFTER INSERT ON x_a
        BEGIN INSERT INTO x_copy SELECT NEW.id, NEW.v, id, email FROM users; END;";
    assert_refused(sql, "trigger reads users");
    let sql = "CREATE TRIGGER x_a_tamper AFTER INSERT ON x_a
        BEGIN UPDATE other_notes SET body = NEW.v; END;";
    assert_refused(sql, "trigger writes another plugin's table");
    let sql = "CREATE TRIGGER x_a_when BEFORE UPDATE ON x_a
        WHEN (SELECT count(*) FROM users) > 0 BEGIN SELECT RAISE(ABORT, 'no'); END;";
    assert_refused(sql, "trigger WHEN reads users");
}

#[test]
fn view_over_a_foreign_table_is_refused() {
    assert_refused(
        "CREATE VIEW x_people AS SELECT email FROM users;",
        "view on users",
    );
    assert_refused(
        "CREATE VIEW x_meta AS SELECT sql FROM sqlite_master;",
        "view on schema",
    );
}

#[test]
fn other_reaches_are_refused() {
    assert_refused(
        "CREATE TABLE x_dump AS SELECT * FROM sqlite_master;",
        "CTAS schema",
    );
    assert_refused(
        "CREATE INDEX x_users_email ON users (email);",
        "index on users",
    );
    assert_refused("CREATE TEMP TABLE x_tmp (a);", "temp table");
    assert_refused(
        "UPDATE x_a SET v = (SELECT email FROM users);",
        "subquery read",
    );
    assert_refused(
        "CREATE TRIGGER x_t AFTER INSERT ON users BEGIN SELECT 1; END;",
        "trigger on users",
    );
}

#[test]
fn own_ddl_and_data_still_apply() {
    let (_d, db) = rig();
    let sql = "ALTER TABLE x_a ADD COLUMN w INTEGER NOT NULL DEFAULT 0;
        CREATE INDEX IF NOT EXISTS x_a_v ON x_a (v);
        CREATE VIEW IF NOT EXISTS x_av AS SELECT id, v FROM x_a;
        CREATE TRIGGER IF NOT EXISTS x_a_log AFTER INSERT ON x_a
          BEGIN INSERT INTO x_copy (id, v) VALUES (NEW.id, NEW.v); END;
        INSERT INTO x_a (v) VALUES ('nocturne');
        UPDATE x_a SET w = 1 WHERE v = 'nocturne';";
    try_v2(&db, sql).unwrap();
    let c = rusqlite::Connection::open(&db).unwrap();
    let n: i64 = c
        .query_row("SELECT count(*) FROM x_copy", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 1, "own trigger fired");
}

fn sorted(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    v.sort();
    v
}

/// Every bundled plugin's real migrations (plugins/<id>/migrations/*.sql, in order)
/// apply clean through the walled FileMigrator on one fresh temp db.
#[test]
fn every_bundled_plugin_applies_clean() {
    let (_d, db) = rig();
    let (mut plugins, mut count) = (0, 0);
    for dir in sorted(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../../plugins")) {
        let Some(id) = dir.file_name().and_then(|n| n.to_str()).map(str::to_string) else {
            continue;
        };
        if !dir.join("migrations").is_dir() {
            continue;
        }
        let mut steps = vec![];
        for (i, f) in sorted(&dir.join("migrations")).iter().enumerate() {
            let sql = Box::leak(std::fs::read_to_string(f).unwrap().into_boxed_str());
            steps.push(Step::new(&id, i as u32 + 1, sql).unwrap());
        }
        (plugins, count) = (plugins + 1, count + steps.len());
        let applied = FileMigrator(db.clone()).apply(&steps);
        applied.unwrap_or_else(|e| panic!("{id}: {e}"));
    }
    assert!(
        plugins >= 16 && count >= 36,
        "{plugins} plugins, {count} migrations"
    );
}
