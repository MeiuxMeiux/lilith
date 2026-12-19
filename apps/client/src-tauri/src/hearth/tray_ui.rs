//! The Tauri side of the Hearth tray. With `lilithd` beside the app's executable the
//! app supervises it (site data in `<profile>/site`, one fixed loopback port), shows a
//! tray icon whose light and menu follow tray.rs, opens the wizard once per boot token
//! and stops lilithd on Quit or any app exit. Without lilithd it does nothing.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tauri::tray::{TrayIcon, TrayIconBuilder};
use tauri::{AppHandle, Manager, RunEvent, Wry};
use tauri_plugin_opener::OpenerExt;

use super::tray::{self, Light, Row};
use super::{apply, versions, Backoff, Launch, Supervisor};

const TOML: &str = "name = \"My site\"\nslug = \"site\"\ndata_dir = \"data\"\n";

pub struct Hearth {
    pub(super) launch: Mutex<Launch>,
    pub(super) port: u16,
    pub(super) sup: Mutex<Option<Supervisor>>,
    pub(super) paused: AtomicBool,
    /// Release root (`hearth.version`, `versions/`), the site and the app's own dir.
    pub(super) root: PathBuf,
    pub(super) site: PathBuf,
    pub(super) beside: PathBuf,
}

impl Hearth {
    /// (previous release, newer installed release when updates are on).
    fn release(&self) -> (Option<String>, Option<String>) {
        let prev = versions::read(&self.root).ok().flatten();
        let on = apply::updates_on();
        let up = on.then(|| apply::pending(&self.root)).flatten();
        (prev.and_then(|s| s.previous), up)
    }
    pub(super) fn start_sup(&self, exe: PathBuf) {
        let mut l = self.launch.lock().unwrap_or_else(|p| p.into_inner());
        l.exe = exe;
        let s = Supervisor::start(l.clone(), Backoff::default()).ok();
        *self.sup.lock().unwrap_or_else(|p| p.into_inner()) = s;
    }
    fn status(&self) -> super::Status {
        let g = self.sup.lock().unwrap_or_else(|p| p.into_inner());
        g.as_ref().map(Supervisor::status).unwrap_or_default()
    }
    pub(super) fn stop(&self) {
        if let Some(s) = self.sup.lock().unwrap_or_else(|p| p.into_inner()).take() {
            s.stop();
        }
    }
}

/// The app exit hook: lilithd never outlives the tray.
pub fn plugin() -> tauri::plugin::TauriPlugin<Wry> {
    tauri::plugin::Builder::new("hearth")
        .on_event(|app, ev| {
            if let (RunEvent::Exit, Some(h)) = (ev, app.try_state::<Arc<Hearth>>()) {
                h.stop();
            }
        })
        .build()
}

/// Starts lilithd and the tray when lilithd ships beside this executable.
pub fn start(app: &tauri::App, profile: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let Some(dir) = std::env::current_exe()?.parent().map(Path::to_path_buf) else {
        return Ok(());
    };
    // The profile is the release root: `versions/<v>/lilithd` wins over the one beside us.
    let exe = apply::lilithd(profile, &dir);
    if !exe.is_file() {
        return Ok(());
    }
    let site = profile.join("site");
    std::fs::create_dir_all(&site)?;
    let toml = site.join("lilith.toml");
    if !toml.exists() {
        std::fs::write(&toml, TOML)?; // first run only; never replaced
    }
    let port = super::port_file(&site.join("hearth.port"))?;
    let launch = super::launch(&exe, &dir, &toml, port);
    let sup = Supervisor::start(launch.clone(), Backoff::default())?;
    let h = Arc::new(Hearth {
        launch: Mutex::new(launch),
        port,
        sup: Mutex::new(Some(sup)),
        paused: AtomicBool::new(false),
        root: profile.to_path_buf(),
        site,
        beside: dir,
    });
    app.manage(Arc::clone(&h));
    // A Linux host without (ayatana-)appindicator panics in tray-icon: keep the app up.
    let build = std::panic::AssertUnwindSafe(|| {
        TrayIconBuilder::with_id("hearth")
            .icon(tray::icon(Light::Amber))
            .tooltip("Lilith is starting")
            .on_menu_event(|app, ev| super::tray_menu::on_menu(app, ev.id().as_ref()))
            .build(app)
    });
    let tray = std::panic::catch_unwind(build).map_err(|_| "no tray library on this system")??;
    let handle = app.handle().clone();
    std::thread::Builder::new()
        .name("hearth-tray".into())
        .spawn(move || tick(&handle, &h, &tray))?;
    Ok(())
}

/// Redraws the tray when its rows change and opens the wizard once per new token.
fn tick(app: &AppHandle<Wry>, h: &Hearth, tray: &TrayIcon<Wry>) {
    let (mut last, mut opened): (Vec<Row>, Option<String>) = (Vec::new(), None);
    loop {
        let st = h.status();
        let paused = h.paused.load(Ordering::SeqCst);
        let ok = !paused && tray::healthy(h.port);
        let (prev, up) = h.release();
        let rows = tray::release(tray::rows(&st, paused, ok), prev.as_deref(), up.as_deref());
        if rows != last {
            let _ = tray::menu(app, &rows).map(|m| tray.set_menu(Some(m)));
            let _ = tray.set_icon(Some(tray::icon(tray::light(&st, paused, ok))));
            let _ = tray.set_tooltip(Some(rows[0].1.as_str()));
            last = rows;
        }
        if ok && st.token.is_some() && st.token != opened {
            if let Some(u) = tray::url(tray::SETUP, h.port, &st) {
                let _ = app.opener().open_url(u, None::<&str>);
            }
            opened = st.token;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
