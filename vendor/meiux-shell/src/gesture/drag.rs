// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The OS half of a `drag` gesture (`library:dragOut`, `stems:drag-out`):
//! Electron's `sender.startDrag({ file, icon: DRAG_ICON })`
//! (apps/shell/electron/main/library/index.ts:357 `startTrackDrag`, reached from
//! ipc-library.ts:62; stems/index.ts:263 `dragStem`) through CrabNebula's `drag`
//! crate (README "Not done", dependency pick). The image is the app's
//! `App::DRAG_ICON`: Windows refuses a drag without one. The path is the one
//! gesture::check accepted from Core's ticket spec; the page never names it.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

use tauri::{AppHandle, Manager, Runtime};

use crate::gesture::Report;
use crate::window::MAIN;

/// A drag the OS never reports back on (GTK can lose `drag-failed`) must not
/// hold the gesture thread forever; Core answers `null` for cancelled too.
const NO_ANSWER: Duration = Duration::from_secs(300);

/// What `drag::start_drag` is asked to move: exactly one file, as Electron.
pub fn request(path: &Path) -> Vec<PathBuf> {
    vec![path.to_path_buf()]
}

/// How the drag ended, as Core's `complete` body: dropped is `done`; a
/// cancel, or no answer at all, is `cancelled`; a drag that never started is `failed`.
pub fn outcome(started: Result<(), String>, ended: Option<drag::DragResult>) -> Report {
    match (started, ended) {
        (Err(e), _) => Report::failed(e),
        (Ok(()), Some(drag::DragResult::Dropped)) => Report::done(),
        (Ok(()), _) => Report::cancelled(),
    }
}

/// Start the drag on the main thread (AppKit, OLE and GTK all require it) and
/// wait here, on the gesture's blocking thread, for its result.
pub fn perform<R: Runtime>(app: &AppHandle<R>, path: &Path, icon: &'static [u8]) -> Report {
    let Some(window) = app.get_webview_window(MAIN) else {
        return Report::failed("no window to drag from");
    };
    let files = request(path);
    let (started_tx, started_rx) = mpsc::channel::<Result<(), String>>();
    let (ended_tx, ended_rx) = mpsc::channel::<drag::DragResult>();
    let queued = app.run_on_main_thread(move || {
        let ended = move |result: drag::DragResult, _cursor: drag::CursorPosition| {
            let _ = ended_tx.send(result);
        };
        #[cfg(target_os = "linux")]
        let started = window.gtk_window().map_err(|e| e.to_string()).and_then(|w| {
            drag::start_drag(
                &w,
                drag::DragItem::Files(files),
                drag::Image::Raw(icon.to_vec()),
                ended,
                Default::default(),
            )
            .map_err(|e| e.to_string())
        });
        #[cfg(not(target_os = "linux"))]
        let started = drag::start_drag(
            &window,
            drag::DragItem::Files(files),
            drag::Image::Raw(icon.to_vec()),
            ended,
            Default::default(),
        )
        .map_err(|e| e.to_string());
        let _ = started_tx.send(started);
    });
    if let Err(e) = queued {
        return Report::failed(e.to_string());
    }
    let started = started_rx.recv().unwrap_or_else(|_| Err("drag was never started".into()));
    let ended = if started.is_ok() { ended_rx.recv_timeout(NO_ANSWER).ok() } else { None };
    outcome(started, ended)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gesture::Outcome;

    #[test]
    fn the_checked_path_is_the_one_file_dragged() {
        assert_eq!(request(Path::new("/lib/a.wav")), vec![PathBuf::from("/lib/a.wav")]);
    }

    #[test]
    fn drop_is_done_cancel_or_silence_is_cancelled_and_no_start_is_failed() {
        assert_eq!(outcome(Ok(()), Some(drag::DragResult::Dropped)), Report::done());
        assert_eq!(outcome(Ok(()), Some(drag::DragResult::Cancel)), Report::cancelled());
        assert_eq!(outcome(Ok(()), None), Report::cancelled());
        let failed = outcome(Err("failed to start drag".into()), Some(drag::DragResult::Dropped));
        assert_eq!(
            (failed.outcome, failed.error.as_deref()),
            (Outcome::Failed, Some("failed to start drag"))
        );
    }
}
