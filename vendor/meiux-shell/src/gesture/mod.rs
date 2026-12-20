// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `core_gesture`: the shell half of the gesture protocol (Core API v1
//! section 4). Core decides and does the work; the shell performs
//! one OS gesture, and only for a single-use, path-free ticket that Core issued.
//! The page hands over `{channel, args}` and gets the channel's envelope back; it
//! never sees a ticket or a path. Pure (no Tauri types) so it tests on its own.
//!
//! The credential is behind `GestureRedeemer` so its type stays swappable (its
//! design is still open): an app's `CoreWiring::gestures` adapts its Core (e.g. an in-process
//! `GestureSession`); `NotWired` answers when Core did not start. The channel
//! table is the app's (`App::GESTURE_CHANNELS`).

use std::collections::HashSet;
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

pub fn envelope_err(error: impl Into<String>, code: &str) -> Value {
    json!({ "ok": false, "error": error.into(), "code": code })
}

/// Core's ticket: 16 random bytes base64url, 22 characters, nothing else. The
/// format check is what makes it path-free: no separator, dot or drive letter fits.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct GestureTicket(String);

impl GestureTicket {
    pub fn parse(raw: &str) -> Result<Self, String> {
        let ok = raw.len() == 22
            && raw.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if ok {
            Ok(Self(raw.to_owned()))
        } else {
            Err("gesture ticket is not 16 bytes base64url".into())
        }
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    PickFolder,
    PickFile,
    SaveFile,
    Confirm,
    Reveal,
    Drag,
    OpenUrl,
    Relaunch,
    QuitInstall,
}

/// What this shell declares when it opens the app Core's gesture session:
/// Core answers `native_required` for the rest.
pub const SHELL_KINDS: [Kind; 8] = [
    Kind::PickFolder,
    Kind::PickFile,
    Kind::SaveFile,
    Kind::Confirm,
    Kind::Reveal,
    Kind::Drag,
    Kind::OpenUrl,
    Kind::Relaunch,
];

/// Step 1 answer: a gesture to perform, or a final envelope (nothing to do).
pub enum Begin {
    Final(Value),
    Gesture { ticket: GestureTicket, kind: Kind, spec: Value },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Outcome {
    Done,
    Cancelled,
    Failed,
}

/// Step 2 body. `paths` only ever come from an OS dialog the shell showed.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    pub outcome: Outcome,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paths: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl Report {
    pub fn done() -> Self {
        Self { outcome: Outcome::Done, paths: None, choice: None, error: None }
    }
    pub fn cancelled() -> Self {
        Self { outcome: Outcome::Cancelled, ..Self::done() }
    }
    pub fn failed(e: impl Into<String>) -> Self {
        Self { outcome: Outcome::Failed, error: Some(e.into()), ..Self::done() }
    }
}

/// Core's side as the shell sees it (in-process today; `POST /v1/shell/gesture`
/// out of process). Core binds each ticket to the session, channel and args.
pub trait GestureRedeemer: Send + Sync {
    fn begin(&self, channel: &str, args: &[Value]) -> Begin;
    fn complete(&self, ticket: &GestureTicket, report: Report) -> Value;
}

/// Until Core's gesture service exists every gesture channel says so honestly.
pub struct NotWired;

impl GestureRedeemer for NotWired {
    fn begin(&self, channel: &str, _args: &[Value]) -> Begin {
        Begin::Final(envelope_err(
            format!("{channel}: Core has no gesture service yet"),
            "native_required",
        ))
    }
    fn complete(&self, _ticket: &GestureTicket, _report: Report) -> Value {
        envelope_err("Core has no gesture service yet", "native_required")
    }
}

mod spec;
pub use spec::*;

/// Tickets already performed in this launch: a replay is refused here even if
/// Core were to accept it, and the OS gesture does not run twice.
#[derive(Default)]
pub struct Ledger(Mutex<HashSet<GestureTicket>>);

impl Ledger {
    fn first_use(&self, ticket: &GestureTicket) -> bool {
        self.0.lock().unwrap_or_else(|p| p.into_inner()).insert(ticket.clone())
    }
}

#[cfg(feature = "agent-picks")]
mod agent_picks;
mod check;
pub use check::run;
mod drag;
pub mod os;
mod secure_confirm;
#[cfg(test)]
use check::{check, Ran};
pub use os::{core_gesture, dispatch, GestureService, GestureTable};
#[cfg(test)]
mod spec_tests;
#[cfg(test)]
mod tests;
