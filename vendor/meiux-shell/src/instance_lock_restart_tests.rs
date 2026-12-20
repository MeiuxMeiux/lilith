// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The app restart (an app's restart command): release the lock, then
//! spawn the new process while this one still runs. A real child process (this
//! test binary re-run on `child_probe`) must take the lock after the release and
//! be refused before it. Before the fix, Windows `release` kept the handle open
//! until exit, so the restart child was refused ('tauri-instance.lock is open').

use std::path::PathBuf;
use std::process::Command;

const DIR_ENV: &str = "MEIUX_LOCK_PROBE_DIR";
const PROBE: &str = "instance_lock::restart_tests::child_probe";

/// Child side: try the lock in `$MEIUX_LOCK_PROBE_DIR`, print the outcome.
/// Without the variable (a normal test run) it does nothing.
#[test]
fn child_probe() {
    let Some(dir) = std::env::var_os(DIR_ENV) else { return };
    match super::acquire(&crate::TEST_ID, &PathBuf::from(dir)) {
        Ok(guard) => {
            println!("PROBE taken");
            guard.release();
        }
        Err(who) => println!("PROBE refused: {who}"),
    }
}

fn probe(dir: &std::path::Path) -> String {
    let out = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", PROBE, "--nocapture", "--test-threads=1"])
        .env(DIR_ENV, dir)
        .output()
        .expect("re-run the test binary");
    let text = String::from_utf8_lossy(&out.stdout).into_owned();
    // The harness prints "test <name> ... " before the probe's own line.
    text.find("PROBE ")
        .map_or("PROBE missing".into(), |i| text[i..].lines().next().unwrap_or("").to_string())
}

#[test]
fn a_restart_child_spawned_after_release_takes_the_lock() {
    let dir = std::env::temp_dir().join(format!("meiux-lock-restart-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let guard = super::acquire(&crate::TEST_ID, &dir).unwrap();
    let held = probe(&dir);
    guard.release();
    let after = probe(&dir); // the guard is still alive here, like the parent during app.restart()
    drop(guard);
    let _ = std::fs::remove_dir_all(&dir);
    assert!(held.starts_with("PROBE refused"), "while held: {held}");
    assert_eq!(after, "PROBE taken", "after release, before this process exits");
}
