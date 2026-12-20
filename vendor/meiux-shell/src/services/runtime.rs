// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The services one launch runs with, built in setup once the profile is
//! resolved and managed as Tauri state ([`crate::run`]). A service the app left
//! off is inert here: no log file, no support bundle, never safe mode.
//!
//! Safe mode's trigger is the marker file `<profile>/safe-mode`
//! ([`super::safe_mode::FLAG_FILE`]): the watchdog writes it after a second
//! crash; a support person can also create it by hand. While it is set the
//! app reads [`Runtime::safe_mode`] (managed state, reachable from
//! `CoreWiring::config` and app commands) and loads no plugins, starts no
//! sidecars and uses its default skin.

use std::path::Path;

use super::log::ShellLog;
use super::safe_mode::SafeMode;
use super::support::{support_report, Redactor, SupportFacts};
use super::Services;

/// How many log lines a support bundle carries.
pub const SUPPORT_TAIL: usize = 500;

/// Refusal text when the app did not turn the support service on.
pub const SUPPORT_OFF: &str = "support bundles are not enabled in this app";

#[derive(Debug, Clone)]
pub struct Runtime {
    log: Option<ShellLog>,
    support: Option<Redactor>,
    safe: SafeMode,
    facts: SupportFacts,
}

impl Runtime {
    /// The runtime for `services` on `profile`.
    pub fn start(services: &Services, profile: &Path, product: &str, version: &str) -> Self {
        let safe = SafeMode::read(profile, services.safe_mode);
        let facts = SupportFacts {
            product: product.to_owned(),
            version: version.to_owned(),
            os: std::env::consts::OS.to_owned(),
            arch: std::env::consts::ARCH.to_owned(),
            profile_dir: profile.display().to_string(),
            safe_mode: safe.active(),
        };
        let log = services.log.then(|| ShellLog::in_profile(profile));
        let runtime = Self { log, support: services.support, safe, facts };
        if runtime.safe.active() {
            runtime.log("safe mode: no plugins, no sidecars, default skin");
        }
        runtime
    }

    /// Append to the shell log when the log service is on; a write error is
    /// dropped (logging must never stop the app).
    pub fn log(&self, line: &str) {
        if let Some(log) = &self.log {
            let _ = log.append(line);
        }
    }

    pub fn log_enabled(&self) -> bool {
        self.log.is_some()
    }

    pub fn safe_mode(&self) -> &SafeMode {
        &self.safe
    }

    /// The redacted support bundle (JSON), or [`SUPPORT_OFF`].
    pub fn support_bundle(&self) -> Result<String, String> {
        let redactor = self.support.ok_or_else(|| SUPPORT_OFF.to_owned())?;
        let tail = self.log.as_ref().map(|log| log.tail(SUPPORT_TAIL)).unwrap_or_default();
        Ok(support_report(&self.facts, &tail, redactor))
    }
}

#[cfg(test)]
#[path = "runtime_tests.rs"]
mod tests;
