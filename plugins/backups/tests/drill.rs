//! Restore drill: drill_ok on a good backup, the live data untouched apart from the one
//! appended drills row; corrupted ciphertext, wrong identity or a row-count mismatch
//! -> drill_failed + exactly one Alert, never presented as ok.

use crate::common;

use common::{bucket, drill, drill_with, Fixture};
use lilith_plugin_backups::{last_verified_age_ms, Drill, DRILL_ALERT_TOPIC};
use lilith_storage::{sha256_hex, ObjectKey, ObjectStore};
use lilith_store::{params, Store};

fn status(store: &Store, id: &str) -> String {
    store
        .read(|c| c.one::<(String,)>("SELECT status FROM backups_drills WHERE id = ?1", [id]))
        .unwrap()
        .0
}

/// Every table except the drills table, row by row, hashed.
fn data_hash(fx: &Fixture) -> String {
    let rows: Vec<(String,)> = fx
        .store
        .read(|c| c.all("SELECT id || ':' || body FROM demo_rows ORDER BY id", []))
        .unwrap();
    let runs: Vec<(String,)> = fx
        .store
        .read(|c| c.all("SELECT id || status FROM backups_runs ORDER BY id", []))
        .unwrap();
    sha256_hex(format!("{rows:?}{runs:?}").as_bytes())
}

#[test]
fn good_backup_drills_ok_and_leaves_live_data_alone() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    fx.insert(40);
    let objects = bucket(dir.path());
    fx.runner(objects.clone()).run("schedule").unwrap();
    assert_eq!(last_verified_age_ms(&fx.store, u64::MAX).unwrap(), None);
    let before = data_hash(&fx);

    let d = drill(&fx, dir.path(), objects.clone());
    let a = d.drill().unwrap();
    let b = d.drill().unwrap();
    assert!(a.ok() && b.ok(), "{a:?} {b:?}");
    assert_eq!(status(&fx.store, &a.id), "drill_ok");
    assert_ne!(a.path, b.path, "each drill restores into its own new dir");
    assert!(a.path.as_ref().unwrap().exists() && b.path.as_ref().unwrap().exists());
    assert_eq!(data_hash(&fx), before);
    assert!(fx.alerts.lock().unwrap().is_empty());
    assert!(last_verified_age_ms(&fx.store, u64::MAX).unwrap().is_some());
}

fn failed_once(fx: &Fixture, d: &Drill) {
    let out = d.drill().unwrap();
    assert!(!out.ok());
    assert_eq!(status(&fx.store, &out.id), "drill_failed");
    let alerts = fx.alerts.lock().unwrap();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert_eq!(alerts[0].topic, DRILL_ALERT_TOPIC);
    assert_eq!(last_verified_age_ms(&fx.store, u64::MAX).unwrap(), None);
}

#[test]
fn corrupted_ciphertext_fails_the_drill() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    fx.insert(5);
    let objects = bucket(dir.path());
    let run = fx.runner(objects.clone()).run("schedule").unwrap();
    let key = ObjectKey::parse(&run.object_key).unwrap();
    let mut ct = objects.get(&key).unwrap();
    let mid = ct.len() / 2;
    ct[mid] ^= 0xff;
    objects.put(&key, &ct).unwrap();
    // Make the manifest agree, so the failure is the decrypt itself.
    let sha = sha256_hex(&ct);
    fx.store
        .write(|c| {
            c.execute(
                "UPDATE backups_runs SET sha256 = ?1 WHERE id = ?2",
                params![sha, run.id],
            )
        })
        .unwrap();
    let d = drill(&fx, dir.path(), objects);
    failed_once(&fx, &d);
}

#[test]
fn wrong_identity_fails_the_drill() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    let objects = bucket(dir.path());
    fx.runner(objects.clone()).run("schedule").unwrap();
    let other = common::x25519();
    let d = drill_with(&fx, dir.path(), objects, other);
    failed_once(&fx, &d);
}

#[test]
fn row_count_mismatch_fails_the_drill() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    fx.insert(9);
    let objects = bucket(dir.path());
    let run = fx.runner(objects.clone()).run("schedule").unwrap();
    fx.store
        .write(|c| {
            c.execute(
                "UPDATE backups_run_counts SET rows = rows + 1 WHERE run_id = ?1
                 AND tbl = 'demo_rows'",
                params![run.id],
            )
        })
        .unwrap();
    let d = drill(&fx, dir.path(), objects);
    failed_once(&fx, &d);
}

#[test]
fn no_backup_yet_fails_the_drill() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    let d = drill(&fx, dir.path(), bucket(dir.path()));
    failed_once(&fx, &d);
}
