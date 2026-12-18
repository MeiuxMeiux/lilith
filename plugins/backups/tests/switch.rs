//! Switching the live database to a restored file (O5-09b): owner + fresh step-up only,
//! verified files only, the old file stays put and unchanged, and every switch (back
//! included) is one more pointer line + switches row + audit row.

use crate::common;

use std::path::PathBuf;

use common::owner::{self, count, sha, Auth, TestAudit};
use common::{bucket, drill, Fixture};
use lilith_plugin_backups::{active_path, Error, Switcher, Verified};
use lilith_store::Store;

struct Rig {
    _dir: tempfile::TempDir,
    fx: Fixture,
    auth: Auth,
    restored: PathBuf,
    pointer: PathBuf,
}

/// Live db with an owner, one backup, one drill_ok restore.
fn rig() -> Rig {
    let dir = tempfile::tempdir().unwrap();
    let fx = Fixture::new(dir.path());
    let auth = owner::install(&fx);
    fx.insert(12);
    let objects = bucket(dir.path());
    fx.runner(objects.clone()).run("schedule").unwrap();
    let out = drill(&fx, dir.path(), objects).drill().unwrap();
    assert!(out.ok(), "{out:?}");
    let pointer = dir.path().join("active-pointer");
    Rig {
        restored: out.path.unwrap(),
        pointer,
        fx,
        auth,
        _dir: dir,
    }
}

fn nothing_written(r: &Rig) {
    assert!(!r.pointer.exists());
    for t in ["backups_switches", "nocturne_audit"] {
        assert_eq!(count(&r.fx.store, &format!("SELECT COUNT(*) FROM {t}")), 0);
    }
}

#[test]
fn non_owner_or_stale_step_up_is_refused_and_writes_nothing() {
    let r = rig();
    let sw = Switcher::new(r.fx.store.clone(), &r.fx.db, &r.pointer);
    let editor = r.auth.session(&r.fx.store, r.auth.editor, true);
    assert!(matches!(sw.owner_step_up(&editor), Err(Error::NotOwner)));
    let plain = r.auth.session(&r.fx.store, r.auth.owner, false);
    assert!(matches!(
        sw.owner_step_up(&plain),
        Err(Error::StepUpRequired)
    ));
    let stale = r.auth.stale(&r.fx.store, r.auth.owner, 6 * 60 * 1000);
    assert!(matches!(
        sw.owner_step_up(&stale),
        Err(Error::StepUpRequired)
    ));
    nothing_written(&r);
}

#[test]
fn unverified_restored_file_is_refused() {
    let r = rig();
    let sw = Switcher::new(r.fx.store.clone(), &r.fx.db, &r.pointer);
    let proof = sw
        .owner_step_up(&r.auth.session(&r.fx.store, r.auth.owner, true))
        .unwrap();
    // A byte-identical copy no drill wrote, with no run given: not verified.
    let copy = r.restored.with_file_name("copy");
    std::fs::copy(&r.restored, &copy).unwrap();
    let plan = sw.plan(&copy, None).unwrap();
    assert!(
        plan.verified.is_none() && plan.refusal.is_some(),
        "{plan:?}"
    );
    assert!(matches!(
        sw.switch(&proof, &plan, &TestAudit),
        Err(Error::Unverified(_))
    ));
    // A wrong run id fails the row-count check.
    let bad = sw.plan(&copy, Some("no-such-run")).unwrap();
    assert!(bad.verified.is_none());
    // A drill-verified file edited after the plan is refused too.
    let mut plan = sw.plan(&r.restored, None).unwrap();
    assert!(matches!(plan.verified, Some(Verified::Drill { .. })));
    plan.new_sha256 = "0".repeat(64);
    assert!(matches!(
        sw.switch(&proof, &plan, &TestAudit),
        Err(Error::Unverified(_))
    ));
    nothing_written(&r);
}

#[test]
fn switch_keeps_old_file_and_switch_back_is_another_switch() {
    let r = rig();
    let sw = Switcher::new(r.fx.store.clone(), &r.fx.db, &r.pointer);
    let (old_sha, new_sha) = (sha(&r.fx.db), sha(&r.restored));
    let plan = sw.plan(&r.restored, None).unwrap();
    assert_eq!(
        (plan.live_sha256.as_str(), plan.new_sha256.as_str()),
        (&*old_sha, &*new_sha)
    );
    let s = r.auth.session(&r.fx.store, r.auth.owner, true);
    let done = sw
        .switch(&sw.owner_step_up(&s).unwrap(), &plan, &TestAudit)
        .unwrap();

    assert!(r.fx.db.exists(), "old file still present");
    assert_eq!(sha(&r.fx.db), old_sha, "old file byte-identical");
    assert_eq!(sha(&r.restored), new_sha);
    assert_eq!(active_path(&r.pointer).unwrap(), Some(done.new.clone()));
    let q = "SELECT COUNT(*) FROM backups_switches WHERE verified LIKE 'drill:%'";
    assert_eq!(count(&r.fx.store, q), 1);
    let q = "SELECT COUNT(*) FROM nocturne_audit WHERE action = 'backups.switch'";
    assert_eq!(count(&r.fx.store, q), 1);
    // Before a reboot, a second switch is refused (one pending switch at a time).
    let again = sw.plan(&r.restored, None).unwrap();
    let s = r.auth.session(&r.fx.store, r.auth.owner, true);
    let refused = sw.switch(&sw.owner_step_up(&s).unwrap(), &again, &TestAudit);
    assert!(matches!(refused, Err(Error::Switch(_))), "{refused:?}");

    // "Reboot" on the restored file, then switch back to the old one.
    let back_store = Store::open(&done.new).unwrap();
    let back = Switcher::new(back_store.clone(), &done.new, &r.pointer);
    let plan = back.plan(&r.fx.db, None).unwrap();
    assert_eq!(plan.verified, Some(Verified::PreviouslyLive), "{plan:?}");
    let s = r.auth.session(&back_store, r.auth.owner, true);
    let proof = back.owner_step_up(&s).unwrap();
    let home = back.switch(&proof, &plan, &TestAudit).unwrap();
    assert_eq!(active_path(&r.pointer).unwrap(), Some(home.new));
    let lines = std::fs::read_to_string(&r.pointer).unwrap();
    assert_eq!(lines.lines().count(), 2, "append-only history");
    assert_eq!(
        count(&back_store, "SELECT COUNT(*) FROM backups_switches"),
        1
    );
    assert!(done.new.exists() && r.fx.db.exists());
}
