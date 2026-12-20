// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! One Tauri shell per profile. The single-instance plugin is keyed by the app
//! identifier (a named mutex on Windows, not configurable), so it would turn a
//! second launch on a *different* `--profile-dir` into a focus of the first
//! window. the app therefore registers the plugin only for the default profile
//! and takes this lock in Core's profile directory for every launch.
//!
//! - Linux/macOS: [`NAME`] is a symlink to `<hostname>-<pid>`, made atomically
//!   (Chromium's `SingletonLock` format, judged by [`classify_symlink`]).
//!   A dead pid on this host is stale:
//!   it is removed and the lock taken.
//! - Windows: [`NAME`] is a file held open without write sharing for the life of
//!   the process; the OS drops it when the process dies, so a crash leaves
//!   nothing held (UNVERIFIED on Windows). [`Guard::release`] closes the
//!   handle, so a restart child spawned after it can take the lock.

use std::path::Path;
#[cfg(unix)]
use std::path::PathBuf;

use crate::AppId;

pub use crate::singleton::{classify_symlink, Holder};
#[cfg(unix)]
use crate::singleton::{host, pid_alive};

/// The lock's name inside Core's profile directory.
pub const NAME: &str = "tauri-instance.lock";

/// The held lock. Kept in app state; [`Guard::release`] runs at exit.
#[derive(Debug)]
pub struct Guard {
    /// The POSIX symlink, removed by [`Guard::release`] if still ours.
    #[cfg(unix)]
    path: PathBuf,
    /// The open handle; [`Guard::release`] closes it (taken out, dropped).
    #[cfg(windows)]
    file: std::sync::Mutex<Option<std::fs::File>>,
}

impl Guard {
    /// Remove the lock if it is still ours. A crash skips this; the next
    /// launch finds the pid dead (POSIX) or the file unheld (Windows).
    pub fn release(&self) {
        #[cfg(unix)]
        if std::fs::read_link(&self.path)
            .is_ok_and(|t| t == Path::new(&own_target(&host(), std::process::id())))
        {
            let _ = std::fs::remove_file(&self.path);
        }
        // Closing the handle frees the lock; holding it until exit refused the
        // adopt/restore restart child (spawned before this process exits).
        #[cfg(windows)]
        drop(self.file.lock().unwrap_or_else(|e| e.into_inner()).take());
    }
}

/// Take the lock in `dir`, or say who holds it. A stale lock is noted and taken.
pub fn acquire(id: &AppId, dir: &Path) -> Result<Guard, String> {
    #[cfg(unix)]
    return acquire_symlink(id, dir, &host(), std::process::id(), &pid_alive);
    #[cfg(windows)]
    let _ = id; // the Windows lock logs nothing
    #[cfg(windows)]
    return acquire_file(dir);
}

#[cfg(unix)]
fn own_target(host: &str, pid: u32) -> String {
    format!("{host}-{pid}")
}

/// POSIX lock with injected host and liveness probes (tests use fakes).
#[cfg(unix)]
pub fn acquire_symlink(
    id: &AppId,
    dir: &Path,
    host: &str,
    pid: u32,
    alive: &dyn Fn(u32) -> bool,
) -> Result<Guard, String> {
    let path = dir.join(NAME);
    // Second pass only after removing a stale lock; losing that race means held.
    for _ in 0..2 {
        match std::os::unix::fs::symlink(own_target(host, pid), &path) {
            Ok(()) => return Ok(Guard { path }),
            Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => {
                return Err(format!("{NAME}: {e}"))
            }
            Err(_) => {}
        }
        let own_pid_or_alive = |p: u32| p != pid && alive(p);
        let lock = match std::fs::read_link(&path) {
            Ok(target) => {
                classify_symlink(&target.to_string_lossy(), Some(host), &own_pid_or_alive)
            }
            Err(e) => Holder::Stale(format!("{NAME} is not a symlink ({e})")),
        };
        match lock {
            Holder::Held(who) => return Err(who),
            Holder::Stale(why) => eprintln!("{}: stale {NAME}: {why}; taking it", id.log_tag),
            Holder::Free => {}
        }
        let _ = std::fs::remove_file(&path);
    }
    Err(format!("{NAME} was taken by another launch"))
}

/// Windows lock: open (creating) with read-only sharing and keep the handle.
#[cfg(windows)]
fn acquire_file(dir: &Path) -> Result<Guard, String> {
    use std::io::Write;
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_SHARE_READ: u32 = 1;
    let path = dir.join(NAME);
    let opened = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .share_mode(FILE_SHARE_READ)
        .open(&path);
    match opened {
        Ok(mut file) => {
            let _ = write!(file, "{}", std::process::id());
            Ok(Guard { file: std::sync::Mutex::new(Some(file)) })
        }
        // ERROR_SHARING_VIOLATION: a live shell has it open.
        Err(e) if e.raw_os_error() == Some(32) => Err(format!("{NAME} is open")),
        Err(e) => Err(format!("{NAME}: {e}")),
    }
}

#[cfg(test)]
#[path = "instance_lock_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "instance_lock_restart_tests.rs"]
mod restart_tests;
