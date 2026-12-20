// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! How setup refuses to start (bad `--profile-dir`, a live predecessor shell or
//! another instance on the same profile). Interactive: an error dialog, then
//! exit 2 when it is dismissed. `<PREFIX>_NONINTERACTIVE=1` (WDIO, lane scripts):
//! the same message on stderr and exit 2 at once, no dialog, so a driver that
//! launched the app sees it die instead of a modal nobody will close. Any build:
//! the variable only skips the dialog, the refusal and its exit code stay.

use std::ffi::OsStr;

use crate::AppId;

/// The exit code of every startup refusal.
pub const EXIT_CODE: i32 = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dialog,
    Exit,
}

/// Pure: only the exact value `1` selects [`Mode::Exit`].
pub fn mode(value: Option<&OsStr>) -> Mode {
    if value == Some(OsStr::new("1")) {
        Mode::Exit
    } else {
        Mode::Dialog
    }
}

/// Explain why the shell will not start, then exit [`EXIT_CODE`]. Core is never
/// started and no window opens.
pub fn refuse(
    id: &AppId,
    app: &tauri::App,
    message: String,
) -> Result<(), Box<dyn std::error::Error>> {
    use tauri_plugin_dialog::{DialogExt, MessageDialogKind};
    eprintln!("{}: {message}", id.log_tag);
    if mode(std::env::var_os(id.noninteractive_env).as_deref()) == Mode::Exit {
        std::process::exit(EXIT_CODE);
    }
    let handle = app.handle().clone();
    let dialog = app.dialog().message(message).title(format!("{} cannot start", id.product));
    dialog.kind(MessageDialogKind::Error).show(move |_| handle.exit(EXIT_CODE));
    Ok(())
}

#[cfg(test)]
#[path = "startup_refusal_tests.rs"]
mod tests;
