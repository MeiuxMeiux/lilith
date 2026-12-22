//! Lilith desktop shell (Tauri 2) on meiux-shell:
//! [`App`] is the whole app contract. The shell owns the window, profile, lock,
//! Core start and stop, and the shell commands; this crate names itself
//! (app_id.rs), wires its Core (core_stub.rs) and builds its menu.

mod app_id;
#[cfg(test)]
mod colour_scan;
pub mod core_stub;
pub mod diagnostics;
#[cfg(test)]
mod diagnostics_deps_tests;
#[cfg(test)]
mod diagnostics_tests;
pub mod hearth;
pub mod hermes;
#[cfg(test)]
mod hermes_tests;
mod redact;
#[cfg(test)]
mod release_keys;
#[cfg(test)]
mod release_keys_tests;
#[cfg(test)]
mod renderer_tests;
#[cfg(test)]
mod tests;

use meiux_shell::menu::model::{self as model, Entry, Native, SubRole};
use meiux_shell::profile::{Build, Profile};
use meiux_shell::services::Services;
use meiux_shell::{App, AppId, WindowSpec};
use tauri::{AppHandle, Wry};

pub use app_id::SERVICES;

/// The merged command list build.rs handed tauri-build (shell's, then the app's).
pub mod built {
    include!(concat!(env!("OUT_DIR"), "/commands.rs"));
}

/// The app's commands while support is on: the one list `run` registers and
/// [`app_commands`] names (save_diagnostics packs the support report, so it rides
/// on support too). Add an app command here and in build.rs.
macro_rules! support_commands {
    ({$($then:tt)*}) => { $($then)*![
        meiux_shell::services::commands::support_bundle,
        crate::diagnostics::save_diagnostics
    ] };
}

macro_rules! names {
    ($($p:path),* $(,)?) => { [$(meiux_shell::build::leaf(stringify!($p))),*] };
}

/// The command names the app registers on top of the shell's for `services`.
pub fn app_commands(services: &Services) -> Vec<&'static str> {
    match services.support {
        Some(_) => support_commands!({ names }).to_vec(),
        None => Vec::new(),
    }
}

// The LILITH_PROFILE_DIR override is for dev/test launches only.
#[cfg(all(feature = "test-profile", not(debug_assertions)))]
compile_error!("the test-profile feature (LILITH_PROFILE_DIR) is for debug builds only");

/// The Lilith app on the generic shell.
pub struct LilithApp;

impl App for LilithApp {
    const ID: AppId = app_id::ID;
    const WINDOW: WindowSpec = app_id::WINDOW;
    const DRAG_ICON: &'static [u8] = app_id::DRAG_ICON;
    type Core = core_stub::StubCore;

    fn build_kind() -> Build {
        Build {
            release: app_id::release_build(),
            opt_in: false,
        }
    }

    /// HEARTH-05b: lilithd beside the executable -> supervise it and show the tray.
    /// A tray failure is reported and the desktop app still starts.
    fn pre_core(
        app: &tauri::App,
        p: &Profile,
        _: bool,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        if let Err(e) = hearth::tray_ui::start(app, &p.user_data) {
            eprintln!("hearth: tray not started: {e}");
        }
        Ok(true)
    }

    fn register(builder: tauri::Builder<Wry>) -> tauri::Builder<Wry> {
        builder.plugin(hearth::tray_ui::plugin())
    }

    fn menu(app: &AppHandle<Wry>) -> tauri::Result<tauri::menu::Menu<Wry>> {
        meiux_shell::menu::build(app, app_id::ID.product, &menu_template())
    }
}

/// File, View and Window menus; every item is the shell's own.
pub fn menu_template() -> Vec<Entry> {
    let custom = |id, label, accel| Entry::Custom {
        id,
        label,
        accel: Some(accel),
    };
    vec![
        Entry::Submenu {
            label: "File",
            role: SubRole::Plain,
            items: vec![Entry::Native(Native::Quit)],
        },
        Entry::Submenu {
            label: "View",
            role: SubRole::Plain,
            items: vec![
                custom(model::RELOAD, "Reload", "CmdOrCtrl+R"),
                custom(
                    model::DEVTOOLS,
                    "Toggle Developer Tools",
                    "CmdOrCtrl+Shift+I",
                ),
            ],
        },
        Entry::Submenu {
            label: "Window",
            role: SubRole::Window,
            items: vec![
                Entry::Native(Native::Minimize),
                Entry::Native(Native::CloseWindow),
            ],
        },
    ]
}

pub fn run() {
    let context = tauri::generate_context!();
    match SERVICES.support {
        Some(_) => {
            meiux_shell::run::<LilithApp>(support_commands!({ meiux_shell::handlers }), context)
        }
        None => meiux_shell::run::<LilithApp>(meiux_shell::handlers![], context),
    }
}
