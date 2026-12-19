//! HEARTH-08 folder target: runs land under `<folder>/lilith-backups`, the bucket gets
//! nothing, a drill reads them back; after switching back to the bucket the folder run
//! still restores. Bad folders are refused; an unusable folder fails the run (row
//! `failed`, no object record). Target rows are append-only.

use crate::common;

use std::sync::Arc;

use common::{bucket, drill, last_run, Fixture};
use lilith_plugin_backups::target::{self, Routed, Target, SUBDIR};
use lilith_plugin_backups::{restore, Error, MIGRATION_V4, MIGRATION_V5};
use lilith_storage::{ObjectKey, ObjectStore};
use lilith_store::migrate::{self, Migration};

fn v5(fx: &Fixture) {
    let ms = [
        Migration::new("backups", 4, MIGRATION_V4).unwrap(),
        Migration::new("backups", 5, MIGRATION_V5).unwrap(),
    ];
    migrate::run(&fx.db, &ms).unwrap();
}

fn set(fx: &Fixture, t: &Target) {
    target::put(&fx.store, "owner", 1, t, |_| Ok(())).unwrap();
}

#[test]
fn folder_runs_land_in_the_folder_and_restore_after_switching_back() {
    let dir = tempfile::tempdir().unwrap();
    let usb = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    v5(&fx);
    fx.insert(25);
    let bkt = bucket(dir.path());
    let objects = Arc::new(Routed::new(fx.store.clone(), bkt.clone()));
    assert_eq!(target::current(&fx.store).unwrap(), Target::Bucket);

    let t = target::folder(usb.path().to_str().unwrap(), &fx.db).unwrap();
    let root = usb.path().canonicalize().unwrap().join(SUBDIR);
    assert_eq!(t, Target::Folder(root.clone()));
    set(&fx, &t);
    let run = fx.runner(objects.clone()).run("manual").unwrap();
    let key = ObjectKey::parse(&run.object_key).unwrap();
    assert!(
        root.join(&run.object_key).is_file(),
        "sealed object in the folder"
    );
    assert!(bkt.head(&key).unwrap().is_none(), "bucket got nothing");

    let o = drill(&fx, dir.path(), objects.clone()).drill().unwrap();
    assert!(o.ok(), "{:?}", o.error);

    set(&fx, &Target::Bucket);
    let run2 = fx.runner(objects.clone()).run("manual").unwrap();
    let key2 = ObjectKey::parse(&run2.object_key).unwrap();
    assert!(bkt.head(&key2).unwrap().is_some(), "back in the bucket");
    assert!(!root.join(&run2.object_key).exists());
    let back = dir.path().join("old-folder-run");
    let r = restore(&fx.store, &*objects, &run.object_key, &fx.identity, &back).unwrap();
    assert!(
        r.path.is_file(),
        "folder run still restores after the switch"
    );

    let n = fx.count("SELECT COUNT(*) FROM backups_targets");
    assert_eq!(n, 2);
    let upd = fx
        .store
        .write(|c| c.execute("UPDATE backups_targets SET path = 'x'", []));
    assert!(upd.is_err(), "targets are append-only");
    let del = fx.store.write(|c| {
        c.execute(
            "DELETE FROM backups_object_targets WHERE kind = 'folder'",
            [],
        )
    });
    assert!(del.is_err(), "object records are append-only");
}

#[test]
fn bad_folders_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    let missing = dir.path().join("nope");
    let inside = dir.path().join("inner");
    std::fs::create_dir_all(&inside).unwrap();
    for f in [
        "relative/dir",
        missing.to_str().unwrap(),
        inside.to_str().unwrap(),
    ] {
        let e = target::folder(f, &fx.db).unwrap_err();
        assert!(matches!(e, Error::Config(_)), "{f}: {e}");
    }
    assert!(!inside.join(SUBDIR).exists(), "nothing made on refusal");
}

#[test]
fn unusable_folder_fails_the_run_without_a_record() {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    v5(&fx);
    let gone = dir.path().join("unplugged-disk");
    set(&fx, &Target::Folder(gone));
    let objects = Arc::new(Routed::new(fx.store.clone(), bucket(dir.path())));
    assert!(fx.runner(objects).run("manual").is_err());
    assert_eq!(last_run(&fx.store).0, "failed");
    assert_eq!(fx.count("SELECT COUNT(*) FROM backups_object_targets"), 0);
    assert_eq!(fx.alerts.lock().unwrap().len(), 1);
}
