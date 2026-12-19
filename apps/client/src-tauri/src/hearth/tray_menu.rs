//! What each tray menu row does (split from tray_ui.rs). Update and Roll back run
//! apply.rs on a worker thread: stop lilithd, snapshot or restore, switch, start again.

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use tauri::{AppHandle, Manager, Wry};
use tauri_plugin_opener::OpenerExt;

use super::apply::{self, Site};
use super::tray;
use super::tray_ui::Hearth;

pub(super) fn on_menu(app: &AppHandle<Wry>, id: &str) {
    let Some(h) = app.try_state::<Arc<Hearth>>() else {
        return;
    };
    let h = Arc::clone(&h);
    match id {
        tray::PAUSE if h.paused.swap(false, Ordering::SeqCst) => {
            h.start_sup(apply::lilithd(&h.root, &h.beside));
        }
        tray::PAUSE => {
            h.paused.store(true, Ordering::SeqCst);
            h.stop();
        }
        tray::LOGS => {
            let _ = app
                .opener()
                .open_path(logs(&h).to_string_lossy(), None::<&str>);
        }
        tray::QUIT => {
            h.stop();
            app.exit(0);
        }
        tray::ROLLBACK | tray::UPDATE => {
            let up = id == tray::UPDATE;
            let _ = std::thread::Builder::new()
                .name("hearth-release".into())
                .spawn(move || release(&h, up));
        }
        other => {
            let st = h.sup.lock().unwrap_or_else(|p| p.into_inner());
            let st = st
                .as_ref()
                .map(super::Supervisor::status)
                .unwrap_or_default();
            if let Some(u) = tray::url(other, h.port, &st) {
                let _ = app.opener().open_url(u, None::<&str>);
            }
        }
    }
}

fn logs(h: &Hearth) -> PathBuf {
    let l = h.launch.lock().unwrap_or_else(|p| p.into_inner());
    l.log.parent().map(PathBuf::from).unwrap_or_default()
}

/// Runs one update (to the newest installed release) or one roll back. Errors are in
/// hearth.log; the tray redraws from `hearth.version` on its next tick.
fn release(h: &Hearth, update: bool) {
    let (logs, db) = (
        logs(h),
        h.site.join("data").join("db").join("lilith.sqlite"),
    );
    let s = Site {
        root: &h.root,
        db: &db,
        logs: &logs,
        beside: &h.beside,
    };
    let (stop, start) = (|| h.stop(), |exe| h.start_sup(exe));
    if !update {
        let _ = s.roll_back(stop, start);
    } else if let Some(v) = apply::pending(&h.root).filter(|_| apply::updates_on()) {
        let _ = s.update(&v, stop, start);
    }
}
