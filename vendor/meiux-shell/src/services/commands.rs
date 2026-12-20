// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The opt-in services' page commands. Not in [`crate::build::SHELL_COMMANDS`]:
//! an app that turns the support service on registers this one itself
//! (`meiux_shell::handlers![meiux_shell::services::support_bundle]`, plus
//! `"support_bundle"` in its build.rs command list and a grant), so an app
//! that never does keeps exactly today's command surface.

use tauri::State;

use super::runtime::Runtime;

/// "Create support bundle": the redacted JSON report (facts + log tail) for
/// the user to save and attach by hand. Errs when support is off.
#[tauri::command]
pub fn support_bundle(runtime: State<'_, Runtime>) -> Result<String, String> {
    runtime.support_bundle()
}
