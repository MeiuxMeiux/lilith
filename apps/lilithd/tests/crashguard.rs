//! W6-03b crashguard: 3 unclean starts in the window -> safe mode (plugin routes 404,
//! plugin rows untouched, admin status says so); a clean stop resets the streak; old
//! unclean starts are ignored; --no-safe-mode is logged; boots.log only ever grows.
#![cfg(feature = "content")]

use crate::rig;

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;

use rig::{parse, reboot, rig, Rig};

fn log_path(r: &Rig) -> PathBuf {
    r.dir.path().join("data/run/boots.log")
}

fn size(r: &Rig) -> u64 {
    std::fs::metadata(log_path(r)).unwrap().len()
}

/// Drop the running boot (no clean record: a crash) and start again; the log must grow.
fn crash_restart(r: Rig) -> Rig {
    let before = size(&r);
    let Rig { dir, .. } = r;
    let r = reboot(dir);
    assert!(size(&r) > before, "boots.log never shrinks");
    r
}

fn plugin_rows(r: &Rig) -> Vec<(String, i64, String)> {
    let q = "SELECT id, enabled, version FROM kernel_plugins ORDER BY id";
    r.booted.state.store.read(|c| c.all(q, [])).unwrap()
}

async fn ping(r: &Rig) -> u16 {
    r.call("GET", "/p/content/ping", None, false, None).await.0
}

#[tokio::test]
async fn three_unclean_starts_mean_safe_mode() {
    let r = rig();
    r.enable_all();
    assert_eq!(ping(&r).await, 200);
    let rows = plugin_rows(&r);
    let r = crash_restart(crash_restart(r));
    assert!(
        r.booted.crash.safe.is_none(),
        "two prior crashes are not a streak"
    );
    let r = crash_restart(r);
    let safe = r.booted.crash.safe.clone().expect("safe mode");
    assert_eq!(safe.streak, 3);
    assert!(r.booted.state.plugins.ids().is_empty());
    assert_eq!(ping(&r).await, 404, "plugin routes are gone in safe mode");
    assert_eq!(plugin_rows(&r), rows, "plugin rows unchanged");
    assert_eq!(r.call("GET", "/health", None, false, None).await.2, "ok");
    assert_eq!(
        r.call("GET", "/admin/api/status", None, false, None)
            .await
            .0,
        401
    );
    let owner = r.owner();
    let (code, _, body) = r
        .call("GET", "/admin/api/status", Some(&owner), false, None)
        .await;
    assert_eq!(code, 200, "{body}");
    let v = parse(&body);
    assert_eq!(v["safe_mode"], true);
    assert_eq!(v["streak"], 3);
    assert!(v["clear"].as_str().unwrap().contains("--no-safe-mode"));
    let editor = r.editor(&owner);
    let res = r
        .call("GET", "/admin/api/status", Some(&editor), false, None)
        .await;
    assert_eq!(res.0, 403, "live RBAC: editors do not see it");
}

#[tokio::test]
async fn clean_stop_resets_the_streak() {
    let r = rig();
    r.booted.crash.clean().unwrap();
    let r = crash_restart(crash_restart(crash_restart(r)));
    assert!(
        r.booted.crash.safe.is_none(),
        "the clean stop broke the streak"
    );
    let r = crash_restart(r);
    assert!(
        r.booted.crash.safe.is_some(),
        "three unclean since the clean stop"
    );
    r.booted.crash.clean().unwrap();
    let r = crash_restart(r);
    assert!(
        r.booted.crash.safe.is_none(),
        "a clean safe-mode run clears it"
    );
}

#[tokio::test]
async fn unclean_starts_outside_the_window_are_ignored() {
    let r = rig();
    let old = 1_000_000u64; // 1970: far outside any window
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(log_path(&r))
        .unwrap();
    for i in 0..3 {
        writeln!(f, "x info lilithd::crashguard boot id=old{i} ms={old}").unwrap();
    }
    let Rig { dir, .. } = r;
    let r = crash_restart(reboot(dir));
    assert!(
        r.booted.crash.safe.is_none(),
        "1 recent + 3 ancient: no streak"
    );
}

#[tokio::test]
async fn no_safe_mode_runs_normally_and_is_logged() {
    let r = crash_restart(crash_restart(crash_restart(rig())));
    assert!(r.booted.crash.safe.is_some());
    let before = size(&r);
    let Rig { dir, .. } = r;
    let env = vec![(OsString::from("LILITH_NO_SAFE_MODE"), OsString::from("1"))];
    let b = lilithd::boot(&rig::opts(dir.path()), env).unwrap();
    assert!(b.crash.safe.is_none());
    assert!(!b.state.plugins.ids().is_empty(), "plugins are back");
    let text = std::fs::read_to_string(dir.path().join("data/run/boots.log")).unwrap();
    assert!(text.len() as u64 > before);
    let last = text.lines().last().unwrap();
    assert!(
        last.contains(" boot ") && last.contains("no_safe_mode=true"),
        "{last}"
    );
}
