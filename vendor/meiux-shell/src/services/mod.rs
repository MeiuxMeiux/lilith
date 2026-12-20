// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! F1f runtime services: each one opt-in and OFF
//! by default, so an app that never turns one on behaves exactly as before.
//! Part 1: log + support report, crash watchdog + safe mode, updater trait.
//! Part 2: [`crate::run`] reads [`crate::App::SERVICES`] ([`runtime`] for log,
//! support and safe mode; [`supervise`] for the watchdog). Nothing here touches
//! the network.
//!
//! TODO: autostart and kiosk. Their per-app defaults are an open decision
//! (NEEDS owner), so neither exists yet.

pub mod commands;
pub mod log;
pub mod runtime;
pub mod safe_mode;
pub mod supervise;
pub mod support;
pub mod updater;
pub mod watchdog;

use std::time::Instant;

pub use commands::support_bundle;
pub use log::ShellLog;
pub use runtime::Runtime;
pub use safe_mode::SafeMode;
pub use support::{support_report, Redactor, SupportFacts};
pub use updater::{NotConfigured, Updater};
pub use watchdog::{Launcher, Watchdog};

/// Which services an app turns on. `Default` is every service OFF.
#[derive(Debug, Clone, Copy, Default)]
pub struct Services {
    /// Rotating `shell.log` under the profile ([`ShellLog`]).
    pub log: bool,
    /// Support report over the log tail. None = off. The app supplies its own
    /// redaction (e.g. its diagnostics bundle redactor), so the shell never
    /// carries a second copy of those rules.
    pub support: Option<Redactor>,
    /// Relaunch once after a crash; a second crash sets safe mode ([`Watchdog`]).
    pub watchdog: bool,
    /// Honour the safe-mode flag ([`SafeMode`]). Off = never in safe mode.
    pub safe_mode: bool,
}

impl Services {
    /// Every service off: [`crate::App::SERVICES`]'s default.
    pub const OFF: Services =
        Services { log: false, support: None, watchdog: false, safe_mode: false };
}

/// Time source, faked in tests.
pub trait Clock {
    fn now(&self) -> Instant;
}

/// The real clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_service_is_off_by_default() {
        let s = Services::default();
        assert!(!s.log && !s.watchdog && !s.safe_mode);
        assert!(s.support.is_none());
        let off = Services::OFF;
        assert!(!off.log && off.support.is_none() && !off.watchdog && !off.safe_mode);
    }
}
