// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The watchdog's process side. With `Services::watchdog` on, [`crate::run`]
//! first calls [`supervise_if_enabled`]: this process becomes a window-less
//! supervisor that re-runs its own executable (same arguments) as the child,
//! relaunches it once after a crash and on a second crash sets the safe-mode
//! flag ([`super::Watchdog`]). The child is marked by [`CHILD_ENV`], whose
//! value is a file the child writes its resolved profile dir into
//! ([`report_profile`]), so the supervisor flags the profile the app really
//! used without resolving it twice.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;

use super::watchdog::{Exit, Launcher, Outcome, Watchdog};
use super::{Services, SystemClock};
use crate::startup_refusal;

/// Set on the child: the path of its profile report file.
pub const CHILD_ENV: &str = "MEIUX_WATCHDOG_REPORT";

/// Exit code of a supervisor that stopped after a second crash.
pub const CRASHED: i32 = 1;

/// Exit 0 and a startup refusal ([`startup_refusal::EXIT_CODE`], e.g. the
/// profile is already in use) are intended; anything else (a panic, a
/// signal, no code at all) is a crash.
pub fn exit_of(code: Option<i32>) -> Exit {
    match code {
        Some(0) | Some(startup_refusal::EXIT_CODE) => Exit::Clean,
        _ => Exit::Crash,
    }
}

/// Runs `exe args` with [`CHILD_ENV`] set to `report`.
pub struct ProcessLauncher {
    pub exe: PathBuf,
    pub args: Vec<OsString>,
    pub report: PathBuf,
    /// The last run's exit code (passed on after a clean quit).
    pub last_code: i32,
}

impl Launcher for ProcessLauncher {
    fn run(&mut self) -> Exit {
        match Command::new(&self.exe).args(&self.args).env(CHILD_ENV, &self.report).status() {
            Ok(status) => {
                self.last_code = status.code().unwrap_or(CRASHED);
                exit_of(status.code())
            }
            Err(e) => {
                eprintln!("watchdog: could not start {}: {e}", self.exe.display());
                self.last_code = CRASHED;
                Exit::Crash
            }
        }
    }

    fn profile(&self) -> Option<PathBuf> {
        let text = std::fs::read_to_string(&self.report).ok()?;
        (!text.is_empty()).then(|| PathBuf::from(text))
    }
}

/// The supervisor's own exit code.
pub fn code_for(outcome: Outcome, last_code: i32) -> i32 {
    match outcome {
        Outcome::Clean => last_code,
        Outcome::SafeMode | Outcome::FlagFailed => CRASHED,
    }
}

/// Some(code) = this process supervised the app and should exit with code;
/// None = run the app here (watchdog off, already the child, or no exe path).
pub fn supervise_if_enabled(services: &Services, log_tag: &str) -> Option<i32> {
    if !services.watchdog || std::env::var_os(CHILD_ENV).is_some() {
        return None;
    }
    let exe = std::env::current_exe()
        .map_err(|e| eprintln!("{log_tag}: watchdog off, no exe path: {e}"))
        .ok()?;
    let report =
        std::env::temp_dir().join(format!("{log_tag}-watchdog-{}.txt", std::process::id()));
    let args = std::env::args_os().skip(1).collect();
    let mut launcher = ProcessLauncher { exe, args, report, last_code: 0 };
    let outcome = Watchdog::new(None).supervise(&mut launcher, &SystemClock);
    let _ = std::fs::remove_file(&launcher.report);
    if outcome != Outcome::Clean {
        eprintln!(
            "{log_tag}: crashed twice in a row ({outcome:?}); the next start is in safe mode"
        );
    }
    Some(code_for(outcome, launcher.last_code))
}

/// Write `profile` to `report` (the child's half; errors are dropped).
pub fn write_report(report: &Path, profile: &Path) {
    let _ = std::fs::write(report, profile.to_string_lossy().as_bytes());
}

/// In the child, once setup resolved the profile: tell the supervisor.
pub fn report_profile(profile: &Path) {
    if let Some(report) = std::env::var_os(CHILD_ENV) {
        write_report(Path::new(&report), profile);
    }
}

#[cfg(test)]
#[path = "supervise_tests.rs"]
mod tests;
