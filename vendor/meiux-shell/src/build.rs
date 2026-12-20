// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Build-time half of the one command list (a single invoke_handler for
//! shell and app commands). std only: an app's build.rs includes this file by
//! `#[path]`, so tauri never enters its build dependencies. [`crate::handlers!`]
//! registers the same names; a crate test keeps the two equal.

use std::path::Path;

/// The shell's own commands, in `handlers!` order.
pub const SHELL_COMMANDS: &[&str] = &[
    "core_info",
    "dialog_open",
    "dialog_save",
    "secret_set",
    "secret_has",
    "secret_delete",
    "window_minimize",
    "window_toggle_maximize",
    "window_is_maximized",
    "window_close",
    "open_external",
    "update_status",
    "core_gesture",
];

/// The command name a stringified handler path names (`a :: b :: name` -> `name`).
pub fn leaf(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path).trim()
}

/// Shell commands then the app's, for `AppManifest::commands`.
pub fn commands(app: &[&str]) -> Vec<&'static str> {
    let app = app.iter().map(|p| &*Box::leak(leaf(p).to_owned().into_boxed_str()));
    SHELL_COMMANDS.iter().copied().chain(app).collect()
}

/// Every `allow-<command>` grant under `dir` names a registered command:
/// a grant for a command that is not in the list is a build error.
pub fn check(dir: &Path, commands: &[&str]) -> Result<(), String> {
    println!("cargo:rerun-if-changed={}", dir.display());
    let Ok(entries) = std::fs::read_dir(dir) else { return Ok(()) };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        for grant in grants(&text) {
            let name = grant.replace('-', "_");
            if !commands.contains(&name.as_str()) {
                return Err(format!(
                    "{}: allow-{grant} grants no registered command",
                    path.display()
                ));
            }
        }
    }
    Ok(())
}

/// The app-command grants in a capability file: quoted `"allow-x"` strings
/// (plugin grants carry a `plugin:` prefix and are skipped).
pub fn grants(text: &str) -> Vec<&str> {
    text.split('"').skip(1).step_by(2).filter_map(|s| s.strip_prefix("allow-")).collect()
}
