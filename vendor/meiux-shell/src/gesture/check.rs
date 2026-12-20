// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! The `core_gesture` sequence (begin, ledger, check, perform, complete) and
//! the shell's own checks on Core's spec before any OS call is made.

use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use super::{
    envelope_err, Begin, ConfirmSpec, DialogSpec, Gesture, GesturePerformer, GestureRedeemer, Kind,
    Ledger, Outcome, Report,
};
use crate::nav::external_url_allowed;

/// What the command hands back: the envelope for the page, and whether the
/// shell must restart once the reply is out (`relaunch`, section 4.3).
#[derive(Debug)]
pub struct Ran {
    pub envelope: Value,
    pub relaunch: bool,
}

fn reply(envelope: Value) -> Ran {
    Ran { envelope, relaunch: false }
}

pub fn run(
    core: &dyn GestureRedeemer,
    os: &dyn GesturePerformer,
    ledger: &Ledger,
    channels: &[&str],
    channel: &str,
    args: &[Value],
) -> Ran {
    if !channels.contains(&channel) {
        return reply(envelope_err(format!("{channel}: not a gesture channel"), "bad_request"));
    }
    let (ticket, kind, spec) = match core.begin(channel, args) {
        Begin::Final(envelope) => return reply(envelope),
        Begin::Gesture { ticket, kind, spec } => (ticket, kind, spec),
    };
    if !ledger.first_use(&ticket) {
        return reply(envelope_err(
            format!("{channel}: gesture ticket already used"),
            "gesture_spent",
        ));
    }
    let report = match check(kind, &spec) {
        Ok(gesture) => os.perform(&gesture),
        Err(e) => Report::failed(e),
    };
    let done = report.outcome == Outcome::Done;
    let envelope = core.complete(&ticket, report);
    let relaunch = kind == Kind::Relaunch && done && envelope.get("ok") == Some(&Value::Bool(true));
    Ran { envelope, relaunch }
}

/// Turn Core's `spec` into a `Gesture`, or refuse it. A refusal is reported to
/// Core as `failed`; the OS is never touched.
pub fn check(kind: Kind, spec: &Value) -> Result<Gesture, String> {
    match kind {
        Kind::PickFolder => Ok(Gesture::PickFolder(dialog(spec)?)),
        Kind::PickFile => Ok(Gesture::PickFile(dialog(spec)?)),
        Kind::SaveFile => Ok(Gesture::SaveFile(dialog(spec)?)),
        Kind::Confirm => {
            let confirm: ConfirmSpec = serde_json::from_value(spec.clone())
                .map_err(|e| format!("bad confirm spec: {e}"))?;
            if confirm.buttons.len() != 2 {
                return Err("confirm needs exactly two buttons (cancel, accept)".into());
            }
            if confirm.secure && confirm.buttons[0] == confirm.buttons[1] {
                return Err("a security confirm needs distinct cancel and accept labels".into());
            }
            Ok(Gesture::Confirm(confirm))
        }
        Kind::Reveal => Ok(Gesture::Reveal(core_path(spec)?)),
        Kind::OpenUrl => {
            let url = spec.get("url").and_then(Value::as_str).ok_or("open-url spec has no url")?;
            if !external_url_allowed(url) {
                return Err("only https links can be opened".into());
            }
            Ok(Gesture::OpenUrl(url.to_owned()))
        }
        Kind::Relaunch => Ok(Gesture::Relaunch),
        // library:dragOut and stems:drag-out: one spec shape (Core path_spec), one code path.
        Kind::Drag => Ok(Gesture::Drag(core_path(spec)?)),
        Kind::QuitInstall => Err("this shell has no updater to install with".into()), // updater hook: F1f
    }
}

impl ConfirmSpec {
    /// The dialog body. `detail` is showMessageBox secondary text (compatibility-proof.ts:237);
    /// tauri-plugin-dialog has no slot for it, so it follows the message after a blank line.
    pub fn text(&self) -> String {
        match self.detail.as_deref().filter(|d| !d.is_empty()) {
            Some(detail) => format!("{}\n\n{detail}", self.message),
            None => self.message.clone(),
        }
    }
}

fn dialog(spec: &Value) -> Result<DialogSpec, String> {
    let spec: DialogSpec =
        serde_json::from_value(spec.clone()).map_err(|e| format!("bad dialog spec: {e}"))?;
    if let Some(name) = &spec.default_name {
        let plain =
            !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\', ':']);
        if !plain {
            return Err("a default file name may not carry a path".into());
        }
    }
    Ok(spec)
}

/// A path Core resolved from an id: absolute, no `.` or `..` step, and not a
/// UNC or device path (those reach the network or a driver on Windows).
fn core_path(spec: &Value) -> Result<PathBuf, String> {
    let raw = spec.get("path").and_then(Value::as_str).ok_or("spec has no path")?;
    if raw.starts_with("\\\\") || raw.starts_with("//") || raw.contains('\0') {
        return Err("network and device paths are refused".into());
    }
    let path = Path::new(raw);
    if !path.is_absolute() {
        return Err("path must be absolute".into());
    }
    if path.components().any(|c| matches!(c, Component::ParentDir | Component::CurDir)) {
        return Err("path may not contain . or ..".into());
    }
    Ok(path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// Core's adapters:run-compatibility-proof plan (wiring/gesture/proof.rs) reaches the performer whole.
    #[test]
    fn confirm_detail_passes_through_to_the_dialog_text() {
        let spec = json!({
            "title": "Run engine compatibility proof", "message": "Restarts the engine.",
            "detail": "Create is paused.", "buttons": ["Cancel", "Run compatibility proof"],
            "defaultId": 0, "cancelId": 0,
        });
        let Ok(Gesture::Confirm(c)) = check(Kind::Confirm, &spec) else {
            panic!("confirm refused")
        };
        assert_eq!(c.detail.as_deref(), Some("Create is paused."));
        assert_eq!(c.text(), "Restarts the engine.\n\nCreate is paused.");
        let bare = ConfirmSpec { detail: Some(String::new()), ..c.clone() };
        assert_eq!(bare.text(), "Restarts the engine.");
        assert_eq!(ConfirmSpec { detail: None, ..c.clone() }.text(), "Restarts the engine.");
        assert!(!c.secure, "an ordinary confirm (no `secure`) stays ordinary");
    }

    /// Core's agent access confirms (wiring/gesture/agent.rs) arrive secure.
    #[test]
    fn a_secure_confirm_reaches_the_performer_and_needs_distinct_labels() {
        let mut spec = json!({
            "title": "Let agents make changes", "message": "Allow?",
            "buttons": ["Cancel", "Allow changes"], "defaultId": 0, "cancelId": 0, "secure": true,
        });
        let Ok(Gesture::Confirm(c)) = check(Kind::Confirm, &spec) else {
            panic!("confirm refused")
        };
        assert!(c.secure);
        spec["buttons"] = json!(["Allow", "Allow"]);
        assert!(check(Kind::Confirm, &spec).unwrap_err().contains("distinct"));
    }
}
