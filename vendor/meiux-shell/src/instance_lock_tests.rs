// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

#![cfg(unix)]

use super::*;
use crate::TEST_ID as ID;
use std::os::unix::fs::symlink;

/// A fresh fake profile directory, removed on drop.
struct TempProfile(PathBuf);

impl TempProfile {
    fn new(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("meiux-instance-test-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
    fn lock(&self) -> PathBuf {
        self.0.join(NAME)
    }
}

impl Drop for TempProfile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn always(_: u32) -> bool {
    true
}

fn never(_: u32) -> bool {
    false
}

#[test]
fn two_profiles_both_start() {
    let (a, b) = (TempProfile::new("a"), TempProfile::new("b"));
    assert!(acquire_symlink(&ID, &a.0, "box", 100, &always).is_ok());
    assert!(acquire_symlink(&ID, &b.0, "box", 200, &always).is_ok());
    assert_eq!(std::fs::read_link(a.lock()).unwrap(), Path::new("box-100"));
    assert_eq!(std::fs::read_link(b.lock()).unwrap(), Path::new("box-200"));
}

#[test]
fn a_second_launch_on_the_same_profile_is_refused() {
    let p = TempProfile::new("same");
    let _first = acquire_symlink(&ID, &p.0, "box", 100, &always).unwrap();
    assert_eq!(acquire_symlink(&ID, &p.0, "box", 200, &always).unwrap_err(), "pid 100");
    // The refused launch left the first lock alone.
    assert_eq!(std::fs::read_link(p.lock()).unwrap(), Path::new("box-100"));
}

#[test]
fn a_dead_pid_is_stale_and_taken() {
    let p = TempProfile::new("stale");
    symlink("box-100", p.lock()).unwrap();
    assert!(acquire_symlink(&ID, &p.0, "box", 200, &never).is_ok());
    assert_eq!(std::fs::read_link(p.lock()).unwrap(), Path::new("box-200"));
}

#[test]
fn junk_in_place_of_the_lock_is_stale() {
    let p = TempProfile::new("junk");
    std::fs::write(p.lock(), "not a symlink").unwrap();
    assert!(acquire_symlink(&ID, &p.0, "box", 200, &always).is_ok());
    let q = TempProfile::new("junk-target");
    symlink("no-pid-here", q.lock()).unwrap();
    assert!(acquire_symlink(&ID, &q.0, "box", 200, &always).is_ok());
}

#[test]
fn our_own_pid_in_a_leftover_lock_is_stale() {
    let p = TempProfile::new("own");
    symlink("box-200", p.lock()).unwrap();
    assert!(acquire_symlink(&ID, &p.0, "box", 200, &always).is_ok());
}

#[test]
fn another_host_holds_the_lock() {
    let p = TempProfile::new("host");
    symlink("other-100", p.lock()).unwrap();
    assert_eq!(acquire_symlink(&ID, &p.0, "box", 200, &never).unwrap_err(), "host other pid 100");
}

#[test]
fn the_real_probes_see_a_live_process() {
    // Our parent (the test harness's launcher) is alive on this host.
    let p = TempProfile::new("live");
    symlink(own_target(&host(), std::os::unix::process::parent_id()), p.lock()).unwrap();
    assert!(acquire(&ID, &p.0).unwrap_err().starts_with("pid "));
}

#[test]
fn release_removes_only_our_own_lock() {
    let p = TempProfile::new("release");
    let guard = acquire(&ID, &p.0).unwrap();
    guard.release();
    assert!(std::fs::symlink_metadata(p.lock()).is_err());
    // Someone else's lock under the same path is left alone.
    symlink("other-1", p.lock()).unwrap();
    guard.release();
    assert!(std::fs::symlink_metadata(p.lock()).is_ok());
}
