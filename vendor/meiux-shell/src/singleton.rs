// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Chromium's process-singleton symlink format, `<hostname>-<pid>`: the shell's
//! own instance lock (instance_lock.rs) and an app's Chromium predecessor
//! (an app's own lock reader) both write it.

#[cfg(unix)]
use std::path::Path;

/// Who holds a Chromium-format singleton lock (this lock, or an app's
/// predecessor's); the shell-owned twin of an app's own lock reader.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Holder {
    Free,
    /// A lock left behind by a process that is gone; carries why.
    Stale(String),
    /// A live process owns the profile; carries who.
    Held(String),
}

/// Classify a `<hostname>-<pid>` lock target. `alive` answers for a pid on this
/// host; another host's lock is held (a shared home cannot be checked).
pub fn classify_symlink(
    target: &str,
    my_host: Option<&str>,
    alive: &dyn Fn(u32) -> bool,
) -> Holder {
    let Some((host, pid)) =
        target.rsplit_once('-').and_then(|(h, p)| Some((h, p.parse::<u32>().ok()?)))
    else {
        return Holder::Stale(format!("unreadable lock target {target:?}"));
    };
    match my_host {
        Some(mine) if mine != host => Holder::Held(format!("host {host} pid {pid}")),
        _ if alive(pid) => Holder::Held(format!("pid {pid}")),
        _ => Holder::Stale(format!("pid {pid} is not running")),
    }
}

/// This machine's hostname, as Chromium writes it (`localhost` when unknown).
#[cfg(unix)]
pub(crate) fn host() -> String {
    let raw = if cfg!(target_os = "linux") {
        std::fs::read_to_string("/proc/sys/kernel/hostname").ok()
    } else {
        std::process::Command::new("hostname")
            .output()
            .ok()
            .and_then(|o| String::from_utf8(o.stdout).ok())
    };
    raw.map(|h| h.trim().to_string())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "localhost".into())
}

#[cfg(unix)]
pub(crate) fn pid_alive(pid: u32) -> bool {
    if cfg!(target_os = "linux") {
        return Path::new("/proc").join(pid.to_string()).exists();
    }
    let probe = std::process::Command::new("kill").args(["-0", &pid.to_string()]).output();
    probe.map(|o| o.status.success()).unwrap_or(false)
}
