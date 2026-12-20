// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! What Core's spec becomes once the shell has checked it (child of
//! `gesture`): the dialog and confirm specs, and the `Gesture` the OS
//! performer receives.

use std::path::PathBuf;

use serde::Deserialize;

use super::Report;

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct DialogSpec {
    pub title: Option<String>,
    pub button: Option<String>,
    pub filters: Vec<Filter>,
    pub default_name: Option<String>,
    pub may_create: bool,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Filter {
    pub name: String,
    pub extensions: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct ConfirmSpec {
    pub title: String,
    pub message: String,
    pub detail: Option<String>,
    pub buttons: Vec<String>,
    /// A security confirm (agent access): Cancel is the default button
    /// (`os.rs` -> `secure_confirm.rs`). Absent = an ordinary confirm.
    pub secure: bool,
}

/// A checked gesture, the only thing the OS performer ever receives.
#[derive(Debug, Clone, PartialEq)]
pub enum Gesture {
    PickFolder(DialogSpec),
    PickFile(DialogSpec),
    SaveFile(DialogSpec),
    Confirm(ConfirmSpec),
    Reveal(PathBuf),
    OpenUrl(String),
    Relaunch,
    /// Drag-out of one file (`library:dragOut`, `stems:drag-out`): Core's `{path}` spec, as reveal.
    Drag(PathBuf),
}

pub trait GesturePerformer {
    fn perform(&self, gesture: &Gesture) -> Report;
}
