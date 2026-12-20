// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The Tauri app itself: start Core in-process beside one window on the app's
//! renderer, hand the page Core's URL and token, expose only what Core cannot do
//! (commands.rs). The order is the first app's lib.rs before F1c, step for step.

use std::sync::Arc;

use tauri::ipc::Invoke;
use tauri::{Manager, Wry};

use crate::core_gate::CoreGate;
use crate::core_start::{new_token, start_beside, CoreInfo};
use crate::gesture::{GestureService, GestureTable};
use crate::services::{supervise, Runtime};
use crate::window::{create_main_window, MAIN};
use crate::{
    core_stop, instance_lock, media, menu, profile, secrets::Keychain, startup_refusal, App,
    CoreBase, CoreWiring,
};

/// Run `A` with `handler` (`crate::handlers!`, the one command list) and its
/// `tauri::generate_context!()`.
pub fn run<A: App>(
    handler: impl Fn(Invoke<Wry>) -> bool + Send + Sync + 'static,
    context: tauri::Context<Wry>,
) {
    // Watchdog on: this process only supervises a child copy of itself.
    if let Some(code) = supervise::supervise_if_enabled(&A::SERVICES, A::ID.log_tag) {
        std::process::exit(code);
    }
    let builder = tauri::Builder::default();
    // Must be the first plugin. A second launch on the default profile focuses
    // the first window. The plugin is keyed by app identifier, not profile, so
    // an overridden profile skips it; instance_lock guards every profile.
    let builder = if uses_default_profile(&A::ID) {
        builder.plugin(tauri_plugin_single_instance::init(|app, argv, cwd| {
            if let Some(window) = app.get_webview_window(MAIN) {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
            A::second_instance(app, &argv, &cwd);
        }))
    } else {
        builder
    };
    A::register(media::register::<A>(builder))
        // Registered for their Rust APIs only; the capability grants the page
        // none of their own commands.
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        // The application menu (menu.rs); Windows/Linux hide the bar (window.rs).
        .menu(A::menu)
        .on_menu_event(|app, event| A::on_menu(app, event.id().as_ref()))
        .manage(menu::ZoomLevel::default())
        .invoke_handler(handler)
        .setup(setup::<A>)
        .build(context)
        .unwrap_or_else(|e| panic!("error while building {}: {e}", A::ID.product))
        .run(|app, event| {
            let log = |line: &str| {
                if let Some(runtime) = app.try_state::<Runtime>() {
                    runtime.log(line);
                }
            };
            if let tauri::RunEvent::ExitRequested { code, .. } = &event {
                core_stop::mark(&A::ID, &format!("ExitRequested (code {code:?})"));
                log(&format!("ExitRequested (code {code:?})"));
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { urls } = &event {
                A::opened_files(app, &crate::opened::file_paths(urls));
            }
            if let tauri::RunEvent::Exit = event {
                core_stop::mark(&A::ID, "Exit");
                log("Exit");
                // Absent when setup refused to start Core (refuse()).
                if let Some(core) = app.try_state::<A::Core>() {
                    core.stop();
                }
                if let Some(lock) = app.try_state::<instance_lock::Guard>() {
                    lock.release();
                }
            }
        });
}

fn setup<A: App>(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    // 'static for the gate and the keychain: a generic associated const is not promoted.
    let id: &'static crate::AppId = Box::leak(Box::new(A::ID));
    let refuse = |app: &tauri::App, message: String| startup_refusal::refuse(id, app, message);
    let release = profile::release_profile(id, &app.path().config_dir()?);
    let resolved = profile::arg_value(std::env::args_os()).and_then(|arg| {
        profile::resolve_for(
            id,
            arg.as_deref(),
            profile::override_value(id).as_deref(),
            release,
            A::build_kind(),
        )
    });
    let profile = match resolved {
        Ok(profile) => profile,
        Err(message) => return refuse(app, message),
    };
    let data_dir = profile.user_data.clone();
    let startup = profile::startup_line(id.log_tag, &profile);
    eprintln!("{startup}");
    if A::SERVICES.watchdog {
        supervise::report_profile(&data_dir);
    }
    if let Err(message) = A::before_lock(app, &profile) {
        return refuse(app, message);
    }
    let existed = data_dir.exists();
    std::fs::create_dir_all(&data_dir)?;
    match instance_lock::acquire(id, &data_dir) {
        Ok(guard) => app.manage(guard),
        Err(who) => {
            let (product, shown) = (id.product, data_dir.display());
            return refuse(app, format!("{product} is already running on this profile ({shown}; {who}). Close it, then start again."));
        }
    };
    // Inert with every service off; pre_core and Core's config can read it.
    let runtime = Runtime::start(
        &A::SERVICES,
        &data_dir,
        id.product,
        &app.package_info().version.to_string(),
    );
    runtime.log(&startup);
    app.manage(runtime);
    if let Some(webview) = &profile.webview {
        std::fs::create_dir_all(webview)?;
    }
    if !A::pre_core(app, &profile, existed)? {
        return Ok(());
    }
    // Core starts on its own thread while this one builds the window with Core's
    // planned address; setup returns only once Core serves or failed (core_start.rs).
    let token = new_token();
    let config = <A::Core as CoreWiring>::config(app, CoreBase { data_dir, token: token.clone() });
    let core = A::Core::default();
    let gate = CoreGate::new(id);
    let (info, shown) = start_beside(id, config, token, &core, |planned| {
        create_main_window::<A>(app, planned, gate.clone(), profile.webview)
            .map(|()| planned.clone())
    });
    if let Ok(planned) = &shown {
        gate.settle(planned, &info);
    }
    if let Some(error) = &info.error {
        eprintln!("{}: {error}", id.log_tag);
        app.state::<Runtime>().log(&format!("core: {error}"));
    }
    let table = GestureTable { channels: A::GESTURE_CHANNELS, drag_icon: A::DRAG_ICON };
    app.manage(Arc::new(GestureService::of(core.gestures(), table)));
    app.manage(core);
    app.manage(Keychain::new(id));
    app.manage::<CoreInfo>(info);
    shown?;
    Ok(())
}

/// No `--profile-dir` (and no dev env override): the single-instance plugin
/// applies. A malformed flag also counts as default; setup refuses it anyway.
fn uses_default_profile(id: &crate::AppId) -> bool {
    !matches!(profile::arg_value(std::env::args_os()), Ok(Some(_)))
        && profile::override_value(id).is_none_or(|v| v.is_empty())
}
