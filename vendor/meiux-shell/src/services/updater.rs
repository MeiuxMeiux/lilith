// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The updater seam. [`NotConfigured`] is today's behaviour, word for word:
//! `update_status` answers `configured: false` (commands.rs) and the
//! `QuitInstall` gesture is refused with gesture/check.rs's message. A real
//! updater (a release-signature check plus an installer hand-off) implements
//! [`Updater`]; nothing here fetches anything.

use crate::commands::UpdateHookStatus;

/// What the `QuitInstall` gesture refuses with when no updater is configured
/// (the same text as gesture/check.rs).
pub const NO_UPDATER: &str = "this shell has no updater to install with";

pub trait Updater: Send + Sync + 'static {
    /// The `update_status` answer for this build.
    fn status(&self, current_version: &str) -> UpdateHookStatus;
    /// Quit and run a downloaded, verified installer.
    fn quit_install(&self) -> Result<(), String>;
}

/// No updater: the shipped default.
#[derive(Debug, Clone, Copy, Default)]
pub struct NotConfigured;

impl Updater for NotConfigured {
    fn status(&self, current_version: &str) -> UpdateHookStatus {
        UpdateHookStatus { configured: false, current_version: current_version.to_owned() }
    }

    fn quit_install(&self) -> Result<(), String> {
        Err(NO_UPDATER.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn not_configured_reports_todays_status_shape() {
        let status = NotConfigured.status("0.1.0");
        assert_eq!(
            serde_json::to_value(status).unwrap(),
            json!({ "configured": false, "currentVersion": "0.1.0" })
        );
    }

    #[test]
    fn not_configured_refuses_install_with_the_gesture_message() {
        assert_eq!(NotConfigured.quit_install(), Err(NO_UPDATER.to_string()));
        assert!(
            include_str!("../gesture/check.rs").contains(NO_UPDATER),
            "same text as the gesture refusal"
        );
    }
}
