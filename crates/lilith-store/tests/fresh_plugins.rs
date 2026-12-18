//! REL-08: a first seed with two plugins in one process. Each plugin's pass is followed
//! by its switch row (`kernel_plugins`) and permission registration (`rbac_*`), which are
//! boot state, not data: the next plugin's pass still takes no snapshot. A content row
//! written after that is data: the next upgrade takes exactly one. Temp dirs only.

use lilith_store::migrate::{run, Migration};
use rusqlite::Connection;

fn m(plugin: &str, version: u32, sql: &str) -> Migration {
    Migration::new(plugin, version, sql).unwrap()
}

fn snapshots(dir: &std::path::Path) -> usize {
    let all = std::fs::read_dir(dir).unwrap().flatten();
    all.filter(|e| e.file_name().to_string_lossy().ends_with(".snapshot"))
        .count()
}

#[test]
fn plugin_switch_rows_are_not_data() {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("nocturne.db");
    let core = m(
        "kernel-core",
        1,
        "CREATE TABLE kernel_plugins (id TEXT PRIMARY KEY, enabled INTEGER);
         CREATE TABLE rbac_permissions (id TEXT PRIMARY KEY, owner TEXT);
         CREATE TABLE rbac_default_grants (role TEXT, perm TEXT);",
    );
    assert!(run(&db, &[core]).unwrap().snapshot.is_none());
    let content = m(
        "nocturne-content",
        1,
        "CREATE TABLE nocturne_pages (id INTEGER);",
    );
    assert!(run(&db, &[content]).unwrap().snapshot.is_none());
    let on = "INSERT INTO kernel_plugins VALUES ('nocturne-content', 1);
              INSERT INTO rbac_permissions VALUES ('pages.edit', 'nocturne-content');
              INSERT INTO rbac_default_grants VALUES ('editor', 'pages.edit');";
    Connection::open(&db).unwrap().execute_batch(on).unwrap();
    let funnels = m(
        "nocturne-funnels",
        1,
        "CREATE TABLE nocturne_funnels_list (id INTEGER);",
    );
    assert!(run(&db, &[funnels]).unwrap().snapshot.is_none());
    assert_eq!(
        snapshots(dir.path()),
        0,
        "two-plugin first seed = 0 snapshots"
    );

    let page = "INSERT INTO nocturne_pages VALUES (1)";
    Connection::open(&db).unwrap().execute(page, []).unwrap();
    let up = m(
        "nocturne-funnels",
        2,
        "CREATE TABLE nocturne_funnels_x (id INTEGER);",
    );
    assert!(run(&db, &[up]).unwrap().snapshot.is_some());
    assert_eq!(snapshots(dir.path()), 1, "a page, then an upgrade = 1");
}
