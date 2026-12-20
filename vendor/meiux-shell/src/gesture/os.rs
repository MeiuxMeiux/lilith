// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The `core_gesture` Tauri command and the OS side of a gesture: dialogs,
//! reveal in the file manager, drag-out (drag.rs), open in the browser, restart. Everything it
//! does was first checked by gesture::check against Core's ticket.

use std::sync::Arc;
use std::time::Duration;

use serde_json::Value;
use tauri::{AppHandle, Runtime, State};
use tauri_plugin_dialog::{
    DialogExt, FileDialogBuilder, FilePath, MessageDialogButtons, MessageDialogResult,
};
use tauri_plugin_opener::OpenerExt;

use crate::gesture::{
    run, DialogSpec, Gesture, GesturePerformer, GestureRedeemer, Ledger, NotWired, Report,
};

/// The app's half of the gesture table (`App::GESTURE_CHANNELS`, `App::DRAG_ICON`).
#[derive(Clone, Copy)]
pub struct GestureTable {
    pub channels: &'static [&'static str],
    pub drag_icon: &'static [u8],
}

/// Tauri state: Core's side of the protocol plus this launch's spent tickets.
pub struct GestureService {
    core: Arc<dyn GestureRedeemer>,
    ledger: Ledger,
    table: GestureTable,
}

impl GestureService {
    pub fn new(core: Arc<dyn GestureRedeemer>, table: GestureTable) -> Self {
        Self { core, ledger: Ledger::default(), table }
    }
    /// Core's redeemer, or (Core did not start) every channel answers
    /// `native_required` instead of pretending.
    pub fn of(core: Option<Arc<dyn GestureRedeemer>>, table: GestureTable) -> Self {
        Self::new(core.unwrap_or_else(|| Arc::new(NotWired)), table)
    }
}

struct Os<R: Runtime>(AppHandle<R>, &'static [u8]);

impl<R: Runtime> Os<R> {
    fn file(&self, spec: &DialogSpec) -> FileDialogBuilder<R> {
        let mut dialog = self.0.dialog().file().set_can_create_directories(spec.may_create);
        if let Some(title) = &spec.title {
            dialog = dialog.set_title(title);
        }
        for filter in &spec.filters {
            let exts: Vec<&str> = filter.extensions.iter().map(String::as_str).collect();
            dialog = dialog.add_filter(&filter.name, &exts);
        }
        // `spec.button` (custom accept label) has no rfd equivalent: OS default label.
        dialog
    }
}

fn picked(paths: Vec<FilePath>) -> Report {
    if paths.is_empty() {
        return Report::cancelled();
    }
    let paths: Result<Vec<String>, String> = paths
        .into_iter()
        .map(|p| p.into_path().map(|p| p.to_string_lossy().into_owned()).map_err(|e| e.to_string()))
        .collect();
    match paths {
        Ok(paths) => Report { paths: Some(paths), ..Report::done() },
        Err(e) => Report::failed(e),
    }
}

fn result_of<E: std::fmt::Display>(result: Result<(), E>) -> Report {
    result.map_or_else(|e| Report::failed(e.to_string()), |()| Report::done())
}

impl<R: Runtime> GesturePerformer for Os<R> {
    fn perform(&self, gesture: &Gesture) -> Report {
        // Dev builds only (agent_picks.rs): a scenario's queued pick, not the OS dialog.
        #[cfg(feature = "agent-picks")]
        if let Some(report) = super::agent_picks::answer(gesture) {
            return report;
        }
        match gesture {
            Gesture::PickFolder(d) => {
                picked(self.file(d).blocking_pick_folder().into_iter().collect())
            }
            Gesture::PickFile(d) => picked(self.file(d).blocking_pick_file().into_iter().collect()),
            Gesture::SaveFile(d) => {
                let mut dialog = self.file(d);
                if let Some(name) = &d.default_name {
                    dialog = dialog.set_file_name(name);
                }
                picked(dialog.blocking_save_file().into_iter().collect())
            }
            Gesture::Confirm(c) if c.secure => super::secure_confirm::ask(&self.0, c),
            Gesture::Confirm(c) => {
                let (cancel, accept) = (c.buttons[0].clone(), c.buttons[1].clone());
                let answer = self
                    .0
                    .dialog()
                    .message(c.text())
                    .title(&c.title)
                    .buttons(MessageDialogButtons::OkCancelCustom(accept.clone(), cancel))
                    .blocking_show_with_result();
                match answer {
                    MessageDialogResult::Ok | MessageDialogResult::Yes => {
                        Report { choice: Some(1), ..Report::done() }
                    }
                    MessageDialogResult::Custom(label) if label == accept => {
                        Report { choice: Some(1), ..Report::done() }
                    }
                    _ => Report::cancelled(),
                }
            }
            Gesture::Reveal(path) => result_of(self.0.opener().reveal_item_in_dir(path)),
            Gesture::Drag(path) => super::drag::perform(&self.0, path, self.1),
            Gesture::OpenUrl(url) => result_of(self.0.opener().open_url(url, None::<&str>)),
            // The restart itself happens after Core's reply (core_gesture below).
            Gesture::Relaunch => Report::done(),
        }
    }
}

/// One command for the app's gesture channels: `{channel, args}` in, the
/// channel's own envelope out (apps/shell/src/lib/core-bridge/tauri-native.ts).
#[tauri::command]
pub async fn core_gesture(
    app: AppHandle,
    service: State<'_, Arc<GestureService>>,
    channel: String,
    args: Vec<Value>,
) -> Result<Value, String> {
    dispatch(app, Arc::clone(service.inner()), channel, args).await
}

/// `core_gesture` without the page: an app's menu items use it.
pub async fn dispatch(
    app: AppHandle,
    service: Arc<GestureService>,
    channel: String,
    args: Vec<Value>,
) -> Result<Value, String> {
    let os = Os(app.clone(), service.table.drag_icon);
    // Dialogs block; keep them off the async workers and the main thread.
    let ran = tauri::async_runtime::spawn_blocking(move || {
        run(service.core.as_ref(), &os, &service.ledger, service.table.channels, &channel, &args)
    })
    .await
    .map_err(|e| e.to_string())?;
    if ran.relaunch {
        // Let the reply reach the page first; Exit then stops Core (shell.rs).
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(250));
            app.request_restart();
        });
    }
    Ok(ran.envelope)
}
