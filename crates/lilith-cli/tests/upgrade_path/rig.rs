//! Rig for upgrade_path: old data dirs from the dumps, HEAD's migrations, and probes.

use lilith_kernel::audit::{self, Event, Verdict};
use lilith_store::migrate::Migration;
use lilith_store::Store;
use rusqlite::Connection;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

const BETA: &str = include_str!("../../../../fixtures/upgrade/beta-schema.sql");
const V021: &str = include_str!("../../../../fixtures/upgrade/v021-schema.sql");

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// HEAD's migrations reachable from this crate: kernel first, then each plugin's SQL files
/// in the tree (`plugins/<dir>/migrations/NNNN_*.sql`, owner = `plugin.toml` id).
pub fn head() -> Vec<Migration> {
    let mut m = vec![audit::migration().expect("audit")];
    m.extend(lilith_kernel::jobs::migrations().expect("jobs"));
    m.extend(lilith_ledger::migrations());
    let mut dirs: Vec<_> = std::fs::read_dir(repo().join("plugins"))
        .expect("plugins")
        .flatten()
        .collect();
    dirs.sort_by_key(|d| d.file_name());
    for d in dirs
        .iter()
        .map(|d| d.path())
        .filter(|d| d.join("migrations").is_dir())
    {
        let manifest = std::fs::read_to_string(d.join("plugin.toml")).expect("plugin.toml");
        let t: toml::Table = manifest.parse().expect("toml");
        let id = t["id"].as_str().expect("id").to_string();
        let mut files: Vec<_> = std::fs::read_dir(d.join("migrations"))
            .expect("dir")
            .flatten()
            .map(|f| f.path())
            .collect();
        files.sort();
        for f in files
            .iter()
            .filter(|f| f.extension().is_some_and(|e| e == "sql"))
        {
            let name = f.file_name().expect("name").to_string_lossy().into_owned();
            let v: u32 = name
                .split('_')
                .next()
                .and_then(|n| n.parse().ok())
                .expect("NNNN_ prefix");
            let sql = std::fs::read_to_string(f).expect("sql");
            m.push(Migration::new(&id, v, &sql).unwrap_or_else(|e| panic!("{name}: {e}")));
        }
    }
    m
}

/// HEAD plus one additive migration it does not have yet: the next release, so a hop from
/// the newest fixture always has something to apply.
pub fn next() -> Vec<Migration> {
    let mut m = head();
    let last = m.iter().filter(|m| m.plugin() == "content");
    let v = last.map(Migration::version).max().expect("content") + 1;
    let sql = "CREATE TABLE content_next_release (id INTEGER PRIMARY KEY)";
    m.push(Migration::new("content", v, sql).expect("additive"));
    m
}

pub fn beta() -> (tempfile::TempDir, PathBuf) {
    data_dir(BETA)
}

pub fn v021() -> (tempfile::TempDir, PathBuf) {
    data_dir(V021)
}

/// An old data dir: `<tmp>/data/db/lilith.sqlite` from the dump, plus three audit rows.
fn data_dir(dump: &str) -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let db = tmp.path().join("data/db/lilith.sqlite");
    std::fs::create_dir_all(db.parent().expect("dir")).expect("mkdir");
    Connection::open(&db)
        .expect("open")
        .execute_batch(dump)
        .expect("dump loads");
    let store = Store::open(&db).expect("store");
    for i in 0..3 {
        let actor = format!("nocturne-admin-{i}");
        let ev = Event {
            actor: &actor,
            action: "post.publish",
            target: "post:1",
            data: "{}",
        };
        audit::append(&store, ev).expect("append");
    }
    (tmp, db)
}

/// Every (kind, name) in the schema, and every (table, column).
pub fn shape(db: &Path) -> BTreeSet<(String, String)> {
    let c = Connection::open(db).expect("open");
    let q = "SELECT type, name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'
             UNION ALL SELECT 'column', m.name || '.' || p.name
             FROM sqlite_master m, pragma_table_info(m.name) p WHERE m.type = 'table'";
    let mut st = c.prepare(q).expect("prepare");
    let rows = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("query");
    rows.collect::<Result<_, _>>().expect("rows")
}

pub fn ledger(db: &Path) -> BTreeSet<(String, u32)> {
    let c = Connection::open(db).expect("open");
    let mut st = c
        .prepare("SELECT plugin, version FROM _migrations")
        .expect("prepare");
    let rows = st
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("query");
    rows.collect::<Result<_, _>>().expect("rows")
}

pub fn chain(db: &Path) -> Verdict {
    audit::verify(&Store::open(db).expect("store")).expect("verify")
}
