//! An upgrade of an install whose plugin is already enabled: the new build's migrations must
//! reach the database at boot (live bug 12-17: intake stuck at v3 with v7 in the code).

use std::path::Path;
use std::sync::Arc;

use lilith_sdk::{MigrationSrc, Plugin};
use lilith_store::Store;

use super::super::{FileMigrator, Plugins};

const V1: &str = "CREATE TABLE IF NOT EXISTS nocturne_notes_items (id INTEGER PRIMARY KEY);";
/// An applied migration whose text changed: the checksum refuses it.
const EDITED: &str = "CREATE TABLE IF NOT EXISTS nocturne_notes_items (id INTEGER);";
const V2: &str = "CREATE TABLE IF NOT EXISTS nocturne_notes_changes (id INTEGER PRIMARY KEY);";
const O1: &str = "CREATE TABLE IF NOT EXISTS nocturne_other_items (id INTEGER PRIMARY KEY);";
const O2: &str = "CREATE TABLE IF NOT EXISTS nocturne_other_changes (id INTEGER PRIMARY KEY);";

struct Build(&'static str, Vec<&'static str>);

impl Plugin for Build {
    fn manifest(&self) -> &'static str {
        self.0
    }
    fn migrations(&self) -> Vec<MigrationSrc> {
        let v = self.1.iter().zip(1..);
        v.map(|(sql, version)| MigrationSrc { version, sql })
            .collect()
    }
}

const NOTES: &str = "id = \"nocturne-notes\"\nname = \"Notes\"\nversion = \"0.1.0\"\n\
    api = \"1.0\"\nkind = \"feature\"\ncapabilities = [\"store:own\"]\n";
const OTHER: &str = "id = \"nocturne-other\"\nname = \"Other\"\nversion = \"0.1.0\"\n\
    api = \"1.0\"\nkind = \"feature\"\ncapabilities = [\"store:own\"]\n";

/// One boot of a build carrying `notes` and `other` migrations over the same database file.
fn boot(db: &Path, notes: &[&'static str], other: &[&'static str]) -> Plugins {
    let ps: Vec<Arc<dyn Plugin>> = vec![
        Arc::new(Build(NOTES, notes.to_vec())),
        Arc::new(Build(OTHER, other.to_vec())),
    ];
    let m = Box::new(FileMigrator(db.to_path_buf()));
    Plugins::load(Store::open(db).unwrap(), m, ps).unwrap().0
}

fn version(db: &Path, plugin: &str) -> u32 {
    let c = rusqlite::Connection::open(db).unwrap();
    let q = "SELECT COALESCE(MAX(version), 0) FROM _migrations WHERE plugin = ?1";
    c.query_row(q, [plugin], |r| r.get(0)).unwrap()
}

fn files(d: &Path) -> usize {
    let all = std::fs::read_dir(d).unwrap().flatten();
    all.filter(|f| f.file_name().to_string_lossy().ends_with(".snapshot"))
        .count()
}

#[test]
fn an_enabled_plugin_gets_the_new_builds_migrations_at_boot() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("lilith.sqlite");
    boot(&db, &[V1], &[O1]).enable("nocturne-notes").unwrap();

    let p = boot(&db, &[V1, V2], &[O1, O2]);
    assert_eq!(
        version(&db, "nocturne-notes"),
        1,
        "load alone migrates nothing"
    );
    assert!(p.sync_migrations().is_empty());
    assert_eq!(version(&db, "nocturne-notes"), 2);
    assert_eq!(version(&db, "nocturne-other"), 0, "disabled stays inert");
    assert!(p.is_enabled("nocturne-notes").unwrap());

    let snaps = files(d.path());
    assert!(p.sync_migrations().is_empty());
    assert_eq!(files(d.path()), snaps, "nothing pending, nothing written");
}

#[test]
fn a_refused_migration_is_reported_and_does_not_stop_the_others() {
    let d = tempfile::tempdir().unwrap();
    let db = d.path().join("lilith.sqlite");
    let p = boot(&db, &[V1], &[O1]);
    p.enable("nocturne-notes").unwrap();
    p.enable("nocturne-other").unwrap();

    let p = boot(&db, &[EDITED, V2], &[O1, O2]);
    let failed = p.sync_migrations();
    assert_eq!(failed.len(), 1, "{failed:?}");
    assert!(failed[0].starts_with("nocturne-notes: "), "{failed:?}");
    assert_eq!(version(&db, "nocturne-notes"), 1);
    assert!(
        p.is_enabled("nocturne-notes").unwrap(),
        "still on, old schema"
    );
    assert_eq!(version(&db, "nocturne-other"), 2);
}
