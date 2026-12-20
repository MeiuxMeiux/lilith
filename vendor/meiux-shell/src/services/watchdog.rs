// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Crash watchdog: run the app, relaunch it once after a crash, and on a
//! second crash set the safe-mode flag ([`super::SafeMode`]) and stop, so the
//! next launch the user makes comes up without plugins or sidecars. A run that
//! stayed up for [`Watchdog::stable`] resets the count. The process side is
//! the [`Launcher`] seam; tests drive a fake one with a fake clock.

use std::path::PathBuf;
use std::time::Duration;

use super::safe_mode::SafeMode;
use super::Clock;

/// How one run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// Normal quit (exit code 0, or any code the app treats as intended).
    Clean,
    /// Abnormal end: a panic, a signal, an unexpected code.
    Crash,
}

/// Starts one run of the app and waits for it to end.
pub trait Launcher {
    fn run(&mut self) -> Exit;
    /// The profile the last run resolved, when the launcher learns it (the
    /// real one does: [`super::supervise`]). None = use [`Watchdog::profile`].
    fn profile(&self) -> Option<PathBuf> {
        None
    }
}

/// How supervision ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The app quit normally.
    Clean,
    /// Two crashes in a row: the safe-mode flag is set.
    SafeMode,
    /// Two crashes, but the flag could not be written (or no profile known).
    FlagFailed,
}

#[derive(Debug, Clone)]
pub struct Watchdog {
    /// The profile that holds the safe-mode flag, when known up front.
    pub profile: Option<PathBuf>,
    /// A run at least this long resets the crash count.
    pub stable: Duration,
}

/// Default for [`Watchdog::stable`]: five minutes up counts as healthy.
pub const DEFAULT_STABLE: Duration = Duration::from_secs(300);

impl Watchdog {
    pub fn new(profile: Option<PathBuf>) -> Self {
        Self { profile, stable: DEFAULT_STABLE }
    }

    /// Run until a clean quit or the second crash in a row.
    pub fn supervise(&self, launcher: &mut dyn Launcher, clock: &dyn Clock) -> Outcome {
        let mut crashes = 0u32;
        loop {
            let started = clock.now();
            if launcher.run() == Exit::Clean {
                return Outcome::Clean;
            }
            if clock.now().duration_since(started) >= self.stable {
                crashes = 0;
            }
            crashes += 1;
            if crashes >= 2 {
                let profile = launcher.profile().or_else(|| self.profile.clone());
                return match profile.map(|p| SafeMode::enter(&p, "crashed twice in a row")) {
                    Some(Ok(())) => Outcome::SafeMode,
                    _ => Outcome::FlagFailed,
                };
            }
        }
    }
}

#[cfg(test)]
#[path = "watchdog_tests.rs"]
mod tests;
