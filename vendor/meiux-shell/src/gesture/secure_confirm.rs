// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! A security confirm (`"secure": true`): Cancel is the focused, default
//! button, so a stray Return or Space never grants access, and Escape or
//! closing the box cancels. tauri-plugin-dialog cannot choose the default
//! button (its `OkCancelCustom` always focuses accept, and it reports Escape as
//! the second button's label), so this child of `os.rs` asks the toolkit
//! directly: GTK on the main thread (Linux), an rfd TaskDialog whose first
//! button is the default (Windows), an rfd NSAlert whose first button is the
//! default (macOS: Return answers Cancel). Anything else fails closed.

use tauri::{AppHandle, Runtime};

use super::{ConfirmSpec, Report};

/// The buttons in toolkit order: index 0 is the default (focused) button.
pub fn order(spec: &ConfirmSpec) -> [&str; 2] {
    [spec.buttons[0].as_str(), spec.buttons[1].as_str()]
}

/// Accepted only for the accept label; any other answer (cancel, Escape,
/// closed box, toolkit error) is a cancel.
pub fn report(answer: Option<&str>, spec: &ConfirmSpec) -> Report {
    let [cancel, accept] = order(spec);
    match answer {
        Some(label) if label == accept && label != cancel => {
            Report { choice: Some(1), ..Report::done() }
        }
        _ => Report::cancelled(),
    }
}

#[cfg(target_os = "linux")]
pub fn ask<R: Runtime>(app: &AppHandle<R>, spec: &ConfirmSpec) -> Report {
    use gtk::prelude::*;
    use gtk::{ButtonsType, DialogFlags, MessageDialog, MessageType, ResponseType};

    let (tx, rx) = std::sync::mpsc::channel::<Option<String>>();
    let owned = spec.clone();
    let shown = app.run_on_main_thread(move || {
        let [cancel, accept] = order(&owned);
        let dialog = MessageDialog::new(
            None::<&gtk::Window>,
            DialogFlags::MODAL,
            MessageType::Warning,
            ButtonsType::None,
            &owned.message,
        );
        dialog.set_title(&owned.title);
        dialog.set_secondary_text(owned.detail.as_deref().filter(|d| !d.is_empty()));
        let cancel_button = dialog.add_button(cancel, ResponseType::Cancel);
        dialog.add_button(accept, ResponseType::Accept);
        dialog.set_default_response(ResponseType::Cancel);
        let labels = (cancel.to_owned(), accept.to_owned());
        dialog.connect_response(move |dialog, response| {
            let label = match response {
                ResponseType::Accept => Some(labels.1.clone()),
                ResponseType::Cancel => Some(labels.0.clone()),
                _ => None,
            };
            // A second send (close() answers DeleteEvent) finds no receiver: ignored.
            let _ = tx.send(label);
            dialog.close();
        });
        dialog.show_all();
        cancel_button.grab_focus();
    });
    if let Err(e) = shown {
        return Report::failed(e.to_string());
    }
    report(rx.recv().ok().flatten().as_deref(), spec)
}

#[cfg(any(windows, target_os = "macos"))]
pub fn ask<R: Runtime>(_app: &AppHandle<R>, spec: &ConfirmSpec) -> Report {
    use rfd::{MessageButtons, MessageDialog, MessageDialogResult, MessageLevel};

    let [cancel, accept] = order(spec);
    // TaskDialog nDefaultButton 0 / NSAlert's first button: Cancel is the default.
    let answer = MessageDialog::new()
        .set_level(MessageLevel::Warning)
        .set_title(&spec.title)
        .set_description(spec.text())
        .set_buttons(MessageButtons::OkCancelCustom(cancel.into(), accept.into()))
        .show();
    match answer {
        MessageDialogResult::Custom(label) => report(Some(&label), spec),
        _ => Report::cancelled(),
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub fn ask<R: Runtime>(_app: &AppHandle<R>, _spec: &ConfirmSpec) -> Report {
    Report::failed("a security confirm is not available on this system")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> ConfirmSpec {
        let buttons = vec!["Cancel".into(), "Allow changes".into()];
        ConfirmSpec {
            title: "t".into(),
            message: "m".into(),
            buttons,
            secure: true,
            ..Default::default()
        }
    }

    #[test]
    fn the_default_button_is_cancel() {
        assert_eq!(order(&spec()), ["Cancel", "Allow changes"]);
        assert_eq!(order(&spec())[0], spec().buttons[0], "index 0 is the toolkit default");
    }

    #[test]
    fn only_the_accept_label_accepts() {
        let s = spec();
        assert_eq!(report(Some("Allow changes"), &s), Report { choice: Some(1), ..Report::done() });
        assert_eq!(report(Some("Cancel"), &s), Report::cancelled());
        assert_eq!(report(None, &s), Report::cancelled(), "Escape / closed box");
        assert_eq!(report(Some("Allow"), &s), Report::cancelled());
        let same = ConfirmSpec { buttons: vec!["Ok".into(), "Ok".into()], ..s };
        assert_eq!(report(Some("Ok"), &same), Report::cancelled());
    }
}
