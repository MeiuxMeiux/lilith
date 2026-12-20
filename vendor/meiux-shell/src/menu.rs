// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The menu engine: an app's model (menu_model.rs types) as `tauri::menu`, and the
//! shell's own custom items. Windows and Linux hide the bar (window.rs); the
//! accelerators stay; the menu model is the app's.

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tauri::menu::{AboutMetadata, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::{AppHandle, Manager, Runtime, WebviewWindow, Wry};

use crate::gesture::{dispatch, GestureService};
use crate::window::MAIN;

#[path = "menu_model.rs"]
pub mod model;
use model::{Entry, Native, SubRole};

type Item<R> = Box<dyn IsMenuItem<R>>;

/// The page zoom level, Electron's `webContents` zoom level (factor 1.2^level).
#[derive(Default)]
pub struct ZoomLevel(Mutex<f64>);

/// The app's model (`entries`, `app_name` in About/Hide/Quit) as a `tauri::menu`.
pub fn build(app: &AppHandle<Wry>, app_name: &str, entries: &[Entry]) -> tauri::Result<Menu<Wry>> {
    let menu = Menu::new(app)?;
    for entry in entries {
        if let Some(item) = item(app, app_name, entry)? {
            menu.append(&*item)?;
        }
    }
    Ok(menu)
}

fn item<R: Runtime>(
    app: &AppHandle<R>,
    app_name: &str,
    entry: &Entry,
) -> tauri::Result<Option<Item<R>>> {
    Ok(Some(match entry {
        Entry::Separator => Box::new(PredefinedMenuItem::separator(app)?),
        Entry::Native(native) => Box::new(predefined(app, app_name, *native)?),
        // Developer tools exist only in debug builds (tauri `devtools` feature off): README.
        Entry::Custom { id, .. } if *id == model::DEVTOOLS && !cfg!(debug_assertions) => {
            return Ok(None)
        }
        Entry::Custom { id, label, accel } => {
            Box::new(MenuItem::with_id(app, *id, *label, true, *accel)?)
        }
        Entry::Submenu { label, role, items } => {
            let submenu = Submenu::new(app, *label, true)?;
            for child in items {
                if let Some(child) = item(app, app_name, child)? {
                    submenu.append(&*child)?;
                }
            }
            #[cfg(target_os = "macos")]
            match role {
                SubRole::Window => submenu.set_as_windows_menu_for_nsapp()?,
                SubRole::Help => submenu.set_as_help_menu_for_nsapp()?,
                SubRole::Plain => {}
            }
            let _: &SubRole = role;
            Box::new(submenu)
        }
    }))
}

/// Electron's role labels (`menu-item-roles.ts`); the OS supplies the action.
fn predefined<R: Runtime>(
    app: &AppHandle<R>,
    app_name: &str,
    native: Native,
) -> tauri::Result<PredefinedMenuItem<R>> {
    use Native::*;
    let t = |text: &str| Some(text.to_owned());
    match native {
        About => {
            let info = app.package_info();
            let meta = AboutMetadata {
                name: t(app_name),
                version: t(&info.version.to_string()),
                ..Default::default()
            };
            PredefinedMenuItem::about(app, Some(&format!("About {app_name}")), Some(meta))
        }
        Services => PredefinedMenuItem::services(app, Some("Services")),
        Hide => PredefinedMenuItem::hide(app, Some(&format!("Hide {app_name}"))),
        HideOthers => PredefinedMenuItem::hide_others(app, Some("Hide Others")),
        ShowAll => PredefinedMenuItem::show_all(app, Some("Show All")),
        Quit => PredefinedMenuItem::quit(app, Some(&format!("Quit {app_name}"))),
        CloseWindow => PredefinedMenuItem::close_window(app, Some("Close Window")),
        Undo => PredefinedMenuItem::undo(app, Some("Undo")),
        Redo => PredefinedMenuItem::redo(app, Some("Redo")),
        Cut => PredefinedMenuItem::cut(app, Some("Cut")),
        Copy => PredefinedMenuItem::copy(app, Some("Copy")),
        Paste => PredefinedMenuItem::paste(app, Some("Paste")),
        SelectAll => PredefinedMenuItem::select_all(app, Some("Select All")),
        Minimize => PredefinedMenuItem::minimize(app, Some("Minimize")),
        Zoom => PredefinedMenuItem::maximize(app, Some("Zoom")),
        BringAllToFront => PredefinedMenuItem::bring_all_to_front(app, Some("Bring All to Front")),
    }
}

/// The shell's custom items (`model::RELOAD` ..); an app runs its own ids first
/// (`App::on_menu`). Predefined items never arrive here; unknown ids do nothing.
pub fn on_event(app: &AppHandle<Wry>, id: &str) {
    let Some(window) = app.get_webview_window(MAIN) else { return };
    let text = |r: tauri::Result<()>| r.map_err(|e| e.to_string());
    let done = match id {
        model::RELOAD => text(window.reload()),
        model::DEVTOOLS => text(toggle_devtools(&window)),
        model::ZOOM_RESET => text(zoom(app, &window, None)),
        model::ZOOM_IN => text(zoom(app, &window, Some(0.5))),
        model::ZOOM_OUT => text(zoom(app, &window, Some(-0.5))),
        model::FULLSCREEN => {
            text(window.is_fullscreen().and_then(|full| window.set_fullscreen(!full)))
        }
        // The titlebar's own commands (commands.rs), as Electron's roles called the same window methods.
        model::MINIMIZE => crate::commands::window_minimize(window),
        model::ZOOM => crate::commands::window_toggle_maximize(window),
        model::CLOSE => crate::commands::window_close(window),
        // Electron app.quit(); RunEvent::Exit then stops Core (lib.rs).
        model::QUIT => {
            app.exit(0);
            Ok(())
        }
        _ => Ok(()),
    };
    if let Err(error) = done {
        tracing::warn!(id, error = %error, "menu item failed");
    }
}

fn toggle_devtools(window: &WebviewWindow) -> tauri::Result<()> {
    #[cfg(debug_assertions)]
    if window.is_devtools_open() {
        window.close_devtools();
    } else {
        window.open_devtools();
    }
    let _ = window;
    Ok(()) // release builds never add the item (item() above)
}

/// Electron's zoomIn/zoomOut step the zoom level by 0.5, resetZoom sets 0.
/// Clamped to Chromium's page zoom factor range (0.25 .. 5).
fn zoom(app: &AppHandle<Wry>, window: &WebviewWindow, step: Option<f64>) -> tauri::Result<()> {
    let state = app.state::<ZoomLevel>();
    let mut level = state.0.lock().unwrap_or_else(|p| p.into_inner());
    let (min, max) = (0.25f64.ln() / 1.2f64.ln(), 5f64.ln() / 1.2f64.ln());
    *level = step.map_or(0.0, |s| (*level + s).clamp(min, max));
    window.set_zoom(1.2f64.powf(*level))
}

/// A menu item that opens Core's `feedback:open` gesture with `kind` (e.g. a Help
/// items, app-menu.ts:16-27: the same path as the Settings button); a failure
/// is logged, as Electron logged it.
pub fn feedback(app: &AppHandle<Wry>, kind: &'static str) {
    let Some(service) = app.try_state::<Arc<GestureService>>().map(|s| Arc::clone(s.inner()))
    else {
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let reply =
            dispatch(app, service, "feedback:open".into(), vec![json!(kind), json!(false)]).await;
        if !matches!(&reply, Ok(envelope) if envelope.get("ok") == Some(&Value::Bool(true))) {
            tracing::warn!(kind, reply = ?reply, "feedback form from the menu failed");
        }
    });
}
