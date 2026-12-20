// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The seam traits: the whole contract an app writes. [`crate::run`]
//! drives them; every hook runs exactly where the
//! code it replaced ran in the first app's lib.rs before F1c.

use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::Arc;

use tauri::http::Uri;
use tauri::menu::Menu;
use tauri::{AppHandle, Builder, Wry};

use crate::core_start::CoreInfo;
use crate::gesture::GestureRedeemer;
use crate::profile::{Build, Profile};
use crate::services::Services;
use crate::AppId;

/// What the shell hands an app's Core wiring at start.
pub struct CoreBase {
    /// The resolved profile directory (Core's data dir).
    pub data_dir: PathBuf,
    /// Fresh random per-launch token ([`crate::core_start::new_token`]).
    pub token: String,
}

/// The app's Core: how it starts on the shell's socket, what it reports, how it stops.
/// The shell manages the value as Tauri state, so app commands can reach it.
pub trait CoreWiring: Default + Send + Sync + 'static {
    /// Everything [`CoreWiring::start`] needs, gathered in setup on the main thread.
    type Config: Send + 'static;
    /// A served Core, kept by [`CoreWiring::keep`].
    type Started: Send + 'static;
    fn config(app: &tauri::App, base: CoreBase) -> Self::Config;
    /// Runs on its own thread; serve on `reserved` (the planned address) when given.
    fn start(config: Self::Config, reserved: Option<TcpListener>) -> Result<Self::Started, String>;
    /// Where a started Core serves.
    fn info(started: &Self::Started) -> CoreInfo;
    fn keep(&self, started: Self::Started);
    /// Runs on the main thread right after the window is built, while Core starts.
    fn after_window(&self) {}
    /// Exit: the app's bounded stop steps (`crate::core_stop`). Absent Core: nothing.
    fn stop(&self);
    /// Core's side of the gesture protocol; None answers `native_required`.
    fn gestures(&self) -> Option<Arc<dyn GestureRedeemer>> {
        None
    }
}

/// The main window's look: title and the off-Windows host background.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSpec {
    pub title: &'static str,
    /// Painted under a translucent body off Windows (Windows keeps Mica).
    pub host_bg: [u8; 3],
}

type SetupResult<T> = Result<T, Box<dyn std::error::Error>>;

/// One desktop app on the shell.
pub trait App: 'static {
    const ID: AppId;
    const WINDOW: WindowSpec;
    /// The gesture channels the page may name (`core_gesture`).
    const GESTURE_CHANNELS: &'static [&'static str] = &[];
    /// PNG shown under a dragged file (Windows refuses a drag without one).
    const DRAG_ICON: &'static [u8];
    /// Custom schemes forwarded to Core's `/v1/media/*` (media.rs).
    const MEDIA_SCHEMES: &'static [&'static str] = &[];
    /// Opt-in runtime services ([`crate::services`]); default every one off.
    const SERVICES: Services = Services::OFF;
    type Core: CoreWiring;
    /// Build kind and release-profile opt-in for this launch (profile.rs).
    fn build_kind() -> Build;
    /// Core's route for one media scheme URL, or None (404).
    fn media_path(_scheme: &str, _uri: &Uri) -> Option<String> {
        None
    }
    /// The application menu (`crate::menu` builds the model).
    fn menu(app: &AppHandle<Wry>) -> tauri::Result<Menu<Wry>>;
    /// A custom menu item; `crate::menu::on_event` runs the shell's own ids.
    fn on_menu(app: &AppHandle<Wry>, id: &str) {
        crate::menu::on_event(app, id);
    }
    /// Before the profile dir is created or locked: Err = refuse with this message.
    fn before_lock(_app: &tauri::App, _profile: &Profile) -> Result<(), String> {
        Ok(())
    }
    /// After the lock, before Core: false = do not start Core or the main window.
    /// `existed`: the profile dir was there before setup created it.
    fn pre_core(_app: &tauri::App, _profile: &Profile, _existed: bool) -> SetupResult<bool> {
        Ok(true)
    }
    /// Extra plugins, windows and schemes.
    fn register(builder: Builder<Wry>) -> Builder<Wry> {
        builder
    }
    /// A second launch on the default profile handed over its argv and cwd
    /// (the shell has already focused the main window). Default: nothing.
    fn second_instance(_app: &AppHandle<Wry>, _argv: &[String], _cwd: &str) {}
    /// macOS: the OS opened these files with the app (Finder double-click,
    /// cold start or running; `RunEvent::Opened`, see opened.rs). Never
    /// called elsewhere, where a file arrives in argv. Default: nothing.
    fn opened_files(_app: &AppHandle<Wry>, _paths: &[PathBuf]) {}
}
