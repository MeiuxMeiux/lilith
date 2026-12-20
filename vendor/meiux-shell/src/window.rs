// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The main window: the bundled renderer, Core's URL and token injected
//! before any page script, per-OS chrome, and the maximize-change event.
//! Title and host colour: [`crate::WindowSpec`]; names: [`crate::AppId`].

use tauri::{Emitter, Manager, WebviewUrl, WebviewWindowBuilder, WindowEvent};

use crate::core_gate::{init_script, CoreGate};
use crate::core_start::CoreInfo;
use crate::{nav, profile, App};

/// The main window's label (capabilities grant by it).
pub const MAIN: &str = "main";

/// Off Windows the body may be translucent and Electron showed the host background through it;
/// WebKit paints its color-scheme canvas there instead (white on light skins), so the root gets
/// `host_bg`: Electron's composite. Windows keeps it transparent for Mica.
#[cfg_attr(windows, allow(dead_code))]
pub fn canvas_script(host_bg: [u8; 3]) -> String {
    let [r, g, b] = host_bg;
    format!(
        "(() => {{ const s = new CSSStyleSheet(); s.replaceSync('html {{ background-color: rgb({r}, {g}, {b}); }}'); document.adoptedStyleSheets = [...document.adoptedStyleSheets, s]; }})();"
    )
}

/// `<offscreen_env>=1` (an [`AppId`](crate::AppId) name, agent/test-only): main
/// window at OFFSCREEN_AT, never activated, off the taskbar (Windows: shown without activation;
/// elsewhere never shown).
const OFFSCREEN_AT: (f64, f64) = (-10000.0, -10000.0);

/// Honored only in a debug build (agent/WDIO builds) or with `--profile-dir` on the command
/// line (staged release lane exes always get it); a release on its default profile ignores it.
pub fn offscreen(env: Option<&std::ffi::OsStr>, debug: bool, profile_arg: bool) -> bool {
    env.is_some_and(|v| v == "1") && (debug || profile_arg)
}

/// Off-screen, Tauri's show() (activates: focus steal) is never called; window_noactivate.rs shows it.
fn show_on_load(offscreen: bool) -> bool {
    !offscreen
}
#[cfg(windows)]
use crate::window_noactivate as noactivate;

fn offscreen_now(env: &str) -> bool {
    let arg = matches!(profile::arg_value(std::env::args_os()), Ok(Some(_)));
    offscreen(std::env::var_os(env).as_deref(), cfg!(debug_assertions), arg)
}

/// `info`: Core's planned address; `gate` turns the page away if Core fails (core_gate.rs).
/// `webview_data`: the webview's data folder; None = Tauri's default (profile.rs, dev/test only).
pub fn create_main_window<A: App>(
    app: &tauri::App,
    info: &CoreInfo,
    gate: CoreGate,
    webview_data: Option<std::path::PathBuf>,
) -> tauri::Result<()> {
    let debug = cfg!(debug_assertions);
    let (tag, env, spec) = (A::ID.log_tag, A::ID.offscreen_env, A::WINDOW);
    let off = offscreen_now(env);
    let handle = app.handle().clone();
    let mut builder = WebviewWindowBuilder::new(app, MAIN, WebviewUrl::App("index.html".into()))
        .title(spec.title)
        .inner_size(1180.0, 760.0)
        .min_inner_size(880.0, 560.0)
        .visible(false)
        .initialization_script(init_script(&A::ID, info))
        // The window only ever shows the bundled renderer (nav.rs), and none holding a dead Core address.
        .on_navigation(move |url| nav::is_app_url(url, debug) && !redirected(&handle, &gate, url))
        // Electron showed on `ready-to-show`; nearest Tauri signal: first finished load.
        .on_page_load(move |window, payload| {
            if !matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                return;
            } else if show_on_load(off) {
                return drop(window.show());
            }
            #[cfg(windows)]
            eprintln!(
                "{tag}: page loaded, shown without activation ({env}=1): {:?}",
                noactivate::show(&window, (OFFSCREEN_AT.0 as i32, OFFSCREEN_AT.1 as i32))
            );
            #[cfg(not(windows))]
            eprintln!("{tag}: page loaded, window kept hidden ({env}=1)");
        });
    if let Some(dir) = webview_data {
        builder = builder.data_directory(dir);
    }
    if off {
        let (x, y) = OFFSCREEN_AT; // + Tauri's WS_EX_NOACTIVATE / no taskbar button, should anything else show it
        builder = builder.position(x, y).focused(false).focusable(false).skip_taskbar(true);
        eprintln!("{tag}: window off-screen ({env}=1)");
    }

    // macOS: traffic lights inset in the custom titlebar; elsewhere frameless, Titlebar.svelte draws them.
    #[cfg(target_os = "macos")]
    {
        builder = builder
            .title_bar_style(tauri::TitleBarStyle::Overlay)
            .hidden_title(true)
            // UNVERIFIED API (added in a 2.x minor; Electron used x: 12, y: 11).
            .traffic_light_position(tauri::LogicalPosition::new(12.0, 11.0));
    }
    #[cfg(not(target_os = "macos"))]
    {
        builder = builder.decorations(false);
    }

    // Windows 11 Mica backdrop needs a transparent window. UNVERIFIED API.
    #[cfg(target_os = "windows")]
    {
        use tauri::window::{Effect, EffectsBuilder};
        builder =
            builder.transparent(true).effects(EffectsBuilder::new().effect(Effect::Mica).build());
    }
    // The host background off Windows (the app's `WindowSpec::host_bg`), under the translucent body.
    #[cfg(not(target_os = "windows"))]
    {
        let [r, g, b] = spec.host_bg;
        builder = builder
            .background_color(tauri::window::Color(r, g, b, 0xff))
            .initialization_script(canvas_script(spec.host_bg));
    }

    let window = builder.build()?;
    // Electron's frameless window shows no menu bar; its accelerators still work.
    #[cfg(not(target_os = "macos"))]
    window.hide_menu()?;
    #[cfg(target_os = "linux")]
    crate::media::allow_cross_origin(&window, A::MEDIA_SCHEMES);

    // Electron sent 'window:maximize-change'; Tauri has no such pair: a resize re-reads and emits on change.
    let emitter = window.clone();
    let last = std::sync::Mutex::new(None::<bool>);
    window.on_window_event(move |event| {
        if let WindowEvent::Resized(_) = event {
            let now = emitter.is_maximized().unwrap_or(false);
            let mut last = last.lock().unwrap_or_else(|p| p.into_inner());
            if *last != Some(now) {
                *last = Some(now);
                let _ = emitter.emit_to(MAIN, "window:maximize-change", now);
            }
        }
    });
    Ok(())
}

/// Core failed after the window was built: load the same page with the error instead.
fn redirected(app: &tauri::AppHandle, gate: &CoreGate, url: &url::Url) -> bool {
    let Some(to) = gate.redirect(url) else { return false };
    let handle = app.clone();
    let _ = app
        .run_on_main_thread(move || drop(handle.get_webview_window(MAIN).map(|w| w.navigate(to))));
    true
}

#[cfg(test)]
#[path = "window_tests.rs"]
mod tests;
