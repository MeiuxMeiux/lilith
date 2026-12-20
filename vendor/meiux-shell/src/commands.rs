// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The shell's native surface for the page. Every command here is in
//! [`crate::build::SHELL_COMMANDS`] and [`crate::handlers!`] (one list; a crate
//! test pins them equal); an app grants each one by one in its capabilities.

use serde::Serialize;
use tauri::{AppHandle, State, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

use crate::core_start::CoreInfo;
use crate::nav::external_url_allowed;
use crate::secrets::Keychain;

pub(crate) type CmdResult<T> = Result<T, String>;

pub(crate) fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

// ── Core ────────────────────────────────────────────────────────────────

#[tauri::command]
pub fn core_info(info: State<'_, CoreInfo>) -> CoreInfo {
    info.inner().clone()
}

// ── Dialogs ─────────────────────────────────────────────────────────────

pub use crate::dialog::*;

// ── Keychain (write-only from the page; Core reads in-process) ──────────

#[tauri::command]
pub fn secret_set(store: State<'_, Keychain>, name: String, value: String) -> CmdResult<()> {
    store.set(&name, &value).map_err(err)
}

#[tauri::command]
pub fn secret_has(store: State<'_, Keychain>, name: String) -> CmdResult<bool> {
    store.get(&name).map(|v| v.is_some()).map_err(err)
}

#[tauri::command]
pub fn secret_delete(store: State<'_, Keychain>, name: String) -> CmdResult<()> {
    store.delete(&name).map_err(err)
}

// ── Window controls (frameless titlebar on Windows/Linux) ───────────────

#[tauri::command]
pub fn window_minimize(window: WebviewWindow) -> CmdResult<()> {
    window.minimize().map_err(err)
}

#[tauri::command]
pub fn window_toggle_maximize(window: WebviewWindow) -> CmdResult<()> {
    if window.is_maximized().map_err(err)? {
        window.unmaximize().map_err(err)
    } else {
        window.maximize().map_err(err)
    }
}

#[tauri::command]
pub fn window_is_maximized(window: WebviewWindow) -> CmdResult<bool> {
    window.is_maximized().map_err(err)
}

#[tauri::command]
pub fn window_close(window: WebviewWindow) -> CmdResult<()> {
    window.close().map_err(err)
}

// ── External links ──────────────────────────────────────────────────────

#[tauri::command]
pub fn open_external(app: AppHandle, url: String) -> CmdResult<()> {
    if !external_url_allowed(&url) {
        return Err("only https links can be opened".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(err)
}

// ── Updater hook ────────────────────────────────────────────────────────

/// No updater is configured in this shell: the builds are unsigned by
/// decision and tauri-plugin-updater refuses to run without a signing key.
/// The page gets an honest "not configured" instead of a fake check; the real
/// hook (Core's release-signature check + an installer hand-off) goes here.
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateHookStatus {
    pub configured: bool,
    pub current_version: String,
}

#[tauri::command]
pub fn update_status(app: AppHandle) -> UpdateHookStatus {
    UpdateHookStatus { configured: false, current_version: app.package_info().version.to_string() }
}
