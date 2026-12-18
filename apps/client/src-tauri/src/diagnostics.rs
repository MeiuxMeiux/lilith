//! BETA-APP-02 "Save diagnostics": a redacted `.tar` written only to the file the user
//! picked in a native save dialog. The dialog opens here in Rust, so the renderer never
//! hands us a path (no dialog or fs grant; the one grant is `save_diagnostics`).
//!
//! Redaction and the archive are the doctor bundle's own code, included by `#[path]`
//! unchanged (std + serde_json only; diagnostics_tests.rs fails if they grow a dep):
//! the client has no repo or lilith.toml for doctor's checks, and lilith-cli would pull
//! egress into the desktop build. The client bundle holds versions.json and support.json
//! (the shell's support report: facts + log tail, re-redacted by doctor's pass).

#[allow(dead_code)]
#[path = "../../../../crates/lilith-cli/src/doctor/redact.rs"]
pub(crate) mod redact;
#[allow(dead_code)]
#[path = "../../../../crates/lilith-cli/src/doctor/bundle_tar.rs"]
pub(crate) mod tar;

use std::path::{Path, PathBuf};

use meiux_shell::services::Runtime;
use serde_json::{json, Value};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

/// The doctor bundle's included sources, for the dependency guard test.
pub const INCLUDED: [&str; 4] = [
    "crates/lilith-cli/src/doctor/redact.rs",
    "crates/lilith-cli/src/doctor/redact_json.rs",
    "crates/lilith-cli/src/doctor/redact_scan.rs",
    "crates/lilith-cli/src/doctor/bundle_tar.rs",
];

/// The member names, in archive order.
pub const MEMBERS: [&str; 2] = ["versions.json", "support.json"];

fn pretty(v: &Value) -> Vec<u8> {
    serde_json::to_string_pretty(&redact::value(v))
        .unwrap_or_default()
        .into_bytes()
}

/// The suggested file name: `lilith-diagnostics-<secs>.tar`.
pub fn default_name(secs: u64) -> String {
    format!("lilith-diagnostics-{secs}.tar")
}

/// Every member (name, bytes); each text passes doctor's redact pass.
pub fn members(product: &str, version: &str, report: &str) -> Vec<(String, Vec<u8>)> {
    let versions = json!({
        "bundle": "lilith-client-diagnostics@1",
        "product": product,
        "version": version,
        "os": std::env::consts::OS,
        "arch": std::env::consts::ARCH,
    });
    // The report is JSON: redact it structurally; anything else line by line.
    let support = match serde_json::from_str::<Value>(report) {
        Ok(v) => pretty(&v),
        Err(_) => redact::text(report).into_bytes(),
    };
    vec![
        (MEMBERS[0].to_string(), pretty(&versions)),
        (MEMBERS[1].to_string(), support),
    ]
}

/// What a save came to: the path written, or the dialog was cancelled (nothing written).
#[derive(Debug, PartialEq, Eq)]
pub enum Saved {
    Wrote(PathBuf),
    Cancelled,
}

/// A typed failure; `code` is what the renderer shows beside the detail.
#[derive(Debug, PartialEq, Eq)]
pub struct DiagError {
    pub code: &'static str,
    pub detail: String,
}

impl DiagError {
    pub fn to_json(&self) -> Value {
        json!({"code": self.code, "detail": self.detail})
    }
}

/// Write the archive to `choice` (a NEW file, mode 0600) and nowhere else; `None` (a
/// cancelled dialog) writes nothing.
pub fn save(
    choice: Option<&Path>,
    members: &[(String, Vec<u8>)],
    secs: u64,
) -> Result<Saved, DiagError> {
    let Some(path) = choice else {
        return Ok(Saved::Cancelled);
    };
    tar::write_new(path, &tar::build(members, secs))
        .map(|()| Saved::Wrote(path.to_path_buf()))
        .map_err(|e| DiagError {
            code: match e.kind() {
                std::io::ErrorKind::AlreadyExists => "exists",
                std::io::ErrorKind::PermissionDenied => "denied",
                _ => "write_failed",
            },
            detail: redact::line(&e.to_string()),
        })
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::SystemTime::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Ask for a save path, then write the bundle there. Ok `{saved, path}`; a cancel is
/// `{saved: false}`; Err `{code, detail}`. Async so the blocking dialog runs off the
/// main thread.
#[tauri::command]
pub async fn save_diagnostics(app: AppHandle, runtime: State<'_, Runtime>) -> Result<Value, Value> {
    let err = |code, detail: String| DiagError { code, detail }.to_json();
    let report = runtime
        .support_bundle()
        .map_err(|e| err("support_off", e))?;
    let pkg = app.package_info();
    let members = members(&pkg.name, &pkg.version.to_string(), &report);
    let secs = now();
    let picked = app
        .dialog()
        .file()
        .set_title("Save diagnostics")
        .set_file_name(default_name(secs))
        .add_filter("Diagnostics archive", &["tar"])
        .blocking_save_file();
    let choice = match picked.map(|p| p.into_path()).transpose() {
        Ok(c) => c,
        Err(e) => return Err(err("bad_path", redact::line(&e.to_string()))),
    };
    match save(choice.as_deref(), &members, secs) {
        Ok(Saved::Wrote(p)) => Ok(json!({"saved": true, "path": p.display().to_string()})),
        Ok(Saved::Cancelled) => Ok(json!({"saved": false})),
        Err(e) => Err(e.to_json()),
    }
}
