//! Restore never in place: a NEW directory and file, an existing target is refused,
//! the live database bytes are untouched, and the restored file verifies.

use crate::common;

use std::path::Path;

use common::{bucket, Fixture};
use lilith_plugin_backups::{restore, verify, Error, RESTORED_FILE};
use lilith_storage::sha256_hex;

fn live_hash(db: &Path) -> String {
    let mut bytes = std::fs::read(db).unwrap();
    let wal = db.with_file_name("live-wal");
    if wal.exists() {
        bytes.extend(std::fs::read(wal).unwrap());
    }
    sha256_hex(&bytes)
}

#[test]
fn restores_into_a_new_dir_and_returns_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    fx.insert(50);
    let objects = bucket(dir.path());
    let run = fx.runner(objects.clone()).run("manual").unwrap();
    let target = dir.path().join("out").join("r1");
    let before = live_hash(&fx.db);

    let r = restore(&fx.store, &*objects, &run.object_key, &fx.identity, &target).unwrap();
    assert_eq!(r.path, target.join(RESTORED_FILE));
    assert_eq!(r.run_id, run.id);
    verify(&fx.store, &r.run_id, &r.path).unwrap();
    assert_eq!(live_hash(&fx.db), before, "live db bytes changed");
}

#[test]
fn refuses_an_existing_target() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    let objects = bucket(dir.path());
    let run = fx.runner(objects.clone()).run("manual").unwrap();
    let target = dir.path().join("taken");
    std::fs::create_dir(&target).unwrap();
    std::fs::write(target.join("keep"), b"mine").unwrap();

    let err = restore(&fx.store, &*objects, &run.object_key, &fx.identity, &target);
    assert!(matches!(err, Err(Error::Restore(m)) if m.contains("exists")));
    assert_eq!(std::fs::read(target.join("keep")).unwrap(), b"mine");
    assert!(!target.join(RESTORED_FILE).exists());

    // Pointing at the live file itself is refused too.
    let err = restore(&fx.store, &*objects, &run.object_key, &fx.identity, &fx.db);
    assert!(matches!(err, Err(Error::Restore(_))));
}

#[test]
fn unknown_or_failed_key_is_refused_without_listing() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    let objects = bucket(dir.path());
    let target = dir.path().join("t");
    let err = restore(
        &fx.store,
        &*objects,
        "db/nope.zst.age",
        &fx.identity,
        &target,
    );
    assert!(matches!(err, Err(Error::Restore(_))));
    assert!(!target.exists());
}

#[test]
fn wrong_identity_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    let objects = bucket(dir.path());
    let run = fx.runner(objects.clone()).run("manual").unwrap();
    let target = dir.path().join("t");
    let other = common::x25519();
    let err = restore(&fx.store, &*objects, &run.object_key, &other, &target);
    assert!(matches!(err, Err(Error::Decrypt(_))));
    assert!(!target.exists());
}

#[test]
fn every_ok_run_has_counts() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    fx.insert(7);
    let run = fx.runner(bucket(dir.path())).run("manual").unwrap();
    let sql = format!(
        "SELECT rows FROM backups_run_counts WHERE run_id = '{}' AND tbl = 'demo_rows'",
        run.id
    );
    assert_eq!(fx.count(&sql), 7);
}
