// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! File dialogs for the page (re-exported by `commands`): open and save, both
//! async so the blocking dialog call runs off the main thread.

use serde::Deserialize;
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;

use crate::commands::{err, CmdResult};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileFilter {
    pub name: String,
    pub extensions: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct DialogOptions {
    pub title: Option<String>,
    pub default_path: Option<String>,
    pub filters: Vec<FileFilter>,
    /// dialog_open only: pick a folder instead of a file.
    pub directory: bool,
    /// dialog_open only: allow several files.
    pub multiple: bool,
}

fn file_dialog<R: tauri::Runtime>(
    app: &AppHandle<R>,
    options: &DialogOptions,
) -> tauri_plugin_dialog::FileDialogBuilder<R> {
    let mut dialog = app.dialog().file();
    if let Some(title) = &options.title {
        dialog = dialog.set_title(title);
    }
    for filter in &options.filters {
        let exts: Vec<&str> = filter.extensions.iter().map(String::as_str).collect();
        dialog = dialog.add_filter(&filter.name, &exts);
    }
    dialog
}

fn to_string_path(path: tauri_plugin_dialog::FilePath) -> CmdResult<String> {
    let path = path.into_path().map_err(err)?;
    Ok(path.to_string_lossy().into_owned())
}

/// Returns the chosen paths; an empty list means the user cancelled.
/// Async so the blocking dialog call runs off the main thread.
#[tauri::command]
pub async fn dialog_open(app: AppHandle, options: Option<DialogOptions>) -> CmdResult<Vec<String>> {
    let options = options.unwrap_or_default();
    let mut dialog = file_dialog(&app, &options);
    if let Some(dir) = &options.default_path {
        dialog = dialog.set_directory(dir);
    }
    let picked = if options.directory {
        dialog.blocking_pick_folder().into_iter().collect::<Vec<_>>()
    } else if options.multiple {
        dialog.blocking_pick_files().unwrap_or_default()
    } else {
        dialog.blocking_pick_file().into_iter().collect::<Vec<_>>()
    };
    picked.into_iter().map(to_string_path).collect()
}

/// Returns the chosen path, or null when the user cancelled. `defaultPath`
/// is used as the suggested file name.
#[tauri::command]
pub async fn dialog_save(
    app: AppHandle,
    options: Option<DialogOptions>,
) -> CmdResult<Option<String>> {
    let options = options.unwrap_or_default();
    let mut dialog = file_dialog(&app, &options);
    if let Some(name) = &options.default_path {
        dialog = dialog.set_file_name(name);
    }
    dialog.blocking_save_file().map(to_string_path).transpose()
}
