// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! `core_gesture` against a fake Core (the real redeemer is Core's card).

use std::cell::RefCell;
use std::sync::Mutex;

use serde_json::{json, Value};

use super::*;

/// A sample app's table (Core API v1 section 4.3 shape) as a fixture; the 4 `window:*` are not gestures.
const CHANNELS: &[&str] = &[
    "storage:choose-location",
    "storage:restart-to-apply",
    "update:install",
    "adapters:import-from-dialog",
    "adapters:run-compatibility-proof",
    "adapters:reveal",
    "adapters:reveal-compatibility-proof",
    "library:reveal",
    "stems:reveal",
    "library:dragOut",
    "stems:drag-out",
    "stems:export",
    "processors:export-benchmark",
    "feedback:open",
    "training:scanFolder",
];
const T1: &str = "AAAAAAAAAAAAAAAAAAAAAA";

/// A path Core would resolve on this platform. `/lib/a.wav` has no drive on
/// Windows, so `Path::is_absolute` is false there and core_path refuses it.
const LIB_A: &str = if cfg!(windows) { "C:\\lib\\a.wav" } else { "/lib/a.wav" };
const DOTDOT: &str = if cfg!(windows) { "C:\\lib\\..\\etc\\passwd" } else { "/lib/../etc/passwd" };

/// Issues one fixed ticket per `begin` (a replaying Core when called twice),
/// binds it to the channel, and refuses a second completion itself.
struct FakeCore {
    kind: &'static str,
    spec: Value,
    issued: Mutex<Option<String>>,
    completed: Mutex<Vec<(String, Report)>>,
}

impl FakeCore {
    fn new(kind: &'static str, spec: Value) -> Self {
        Self { kind, spec, issued: Mutex::new(None), completed: Mutex::new(Vec::new()) }
    }
    fn reports(&self) -> Vec<Report> {
        self.completed.lock().unwrap().iter().map(|(_, r)| r.clone()).collect()
    }
}

impl GestureRedeemer for FakeCore {
    fn begin(&self, channel: &str, _args: &[Value]) -> Begin {
        *self.issued.lock().unwrap() = Some(channel.to_owned());
        let kind = serde_json::from_value(json!(self.kind)).unwrap();
        Begin::Gesture { ticket: GestureTicket::parse(T1).unwrap(), kind, spec: self.spec.clone() }
    }
    fn complete(&self, ticket: &GestureTicket, report: Report) -> Value {
        let mut done = self.completed.lock().unwrap();
        if done.iter().any(|(t, _)| t == ticket.as_str()) {
            return envelope_err("spent", "gesture_spent");
        }
        let paths = report.paths.clone();
        done.push((ticket.as_str().to_owned(), report));
        json!({ "ok": true, "data": paths })
    }
}

#[derive(Default)]
struct FakeOs {
    seen: RefCell<Vec<Gesture>>,
    pick: Option<&'static str>,
}

impl GesturePerformer for FakeOs {
    fn perform(&self, gesture: &Gesture) -> Report {
        self.seen.borrow_mut().push(gesture.clone());
        match self.pick {
            Some(p) => Report { paths: Some(vec![p.into()]), ..Report::done() },
            None => Report::cancelled(),
        }
    }
}

fn go(core: &FakeCore, os: &FakeOs, ledger: &Ledger, channel: &str) -> Ran {
    run(core, os, ledger, CHANNELS, channel, &[json!("arg")])
}

#[test]
fn pick_folder_runs_once_and_returns_cores_envelope() {
    let core = FakeCore::new(
        "pick-folder",
        json!({"title": "Export stems to a folder", "mayCreate": true}),
    );
    let os = FakeOs { pick: Some("/picked/by/user"), ..FakeOs::default() };
    let ran = go(&core, &os, &Ledger::default(), "stems:export");
    assert_eq!(ran.envelope, json!({"ok": true, "data": ["/picked/by/user"]}));
    assert!(!ran.relaunch);
    let seen = os.seen.borrow();
    assert!(
        matches!(&seen[..], [Gesture::PickFolder(d)] if d.may_create && d.title.as_deref() == Some("Export stems to a folder"))
    );
    assert_eq!(*core.issued.lock().unwrap(), Some("stems:export".into()));
}

#[test]
fn replayed_ticket_is_refused_without_a_second_gesture() {
    let core = FakeCore::new("reveal", json!({"path": LIB_A}));
    let os = FakeOs::default();
    let ledger = Ledger::default();
    go(&core, &os, &ledger, "library:reveal");
    let again = go(&core, &os, &ledger, "library:reveal");
    assert_eq!(again.envelope["code"], "gesture_spent");
    assert_eq!(os.seen.borrow().len(), 1);
    assert_eq!(core.reports().len(), 1);
    // And Core refuses a second completion on its own.
    assert_eq!(
        core.complete(&GestureTicket::parse(T1).unwrap(), Report::done())["code"],
        "gesture_spent"
    );
}

#[test]
fn wrong_reveal_paths_are_refused_before_the_os() {
    for bad in
        ["relative/a.wav", DOTDOT, "\\\\server\\share\\a.wav", "//server/share", "/lib/a\0b", ""]
    {
        let core = FakeCore::new("reveal", json!({"path": bad}));
        let os = FakeOs::default();
        go(&core, &os, &Ledger::default(), "stems:reveal");
        assert!(os.seen.borrow().is_empty(), "{bad:?} reached the OS");
        assert_eq!(core.reports()[0].outcome, Outcome::Failed, "{bad:?}");
    }
    let core = FakeCore::new("reveal", json!({}));
    let os = FakeOs::default();
    go(&core, &os, &Ledger::default(), "stems:reveal");
    assert!(os.seen.borrow().is_empty());
}

#[test]
fn non_gesture_channels_and_unwired_core_never_reach_the_os() {
    let os = FakeOs::default();
    let ran = run(&NotWired, &os, &Ledger::default(), CHANNELS, "window:minimize", &[]);
    assert_eq!(ran.envelope["code"], "bad_request");
    let ran = run(&NotWired, &os, &Ledger::default(), CHANNELS, "library:reveal", &[json!("t1")]);
    assert_eq!(ran.envelope["ok"], false);
    assert_eq!(ran.envelope["code"], "native_required");
    assert!(os.seen.borrow().is_empty());
}

#[test]
fn relaunch_only_after_core_accepts_a_done_gesture() {
    let core = FakeCore::new("relaunch", json!({}));
    let os = FakeOs { pick: Some("/unused"), ..FakeOs::default() };
    assert!(go(&core, &os, &Ledger::default(), "storage:restart-to-apply").relaunch);
    let core = FakeCore::new("relaunch", json!({}));
    assert!(
        !go(&core, &FakeOs::default(), &Ledger::default(), "storage:restart-to-apply").relaunch
    );
}

#[test]
fn both_drag_channels_drag_cores_path_through_one_gesture() {
    for channel in ["library:dragOut", "stems:drag-out"] {
        let core = FakeCore::new("drag", json!({"path": LIB_A}));
        let os = FakeOs::default();
        go(&core, &os, &Ledger::default(), channel);
        assert_eq!(*os.seen.borrow(), vec![Gesture::Drag(LIB_A.into())], "{channel}");
        let bad = FakeCore::new("drag", json!({"path": DOTDOT}));
        go(&bad, &os, &Ledger::default(), channel);
        assert_eq!(
            (os.seen.borrow().len(), bad.reports()[0].outcome),
            (1, Outcome::Failed),
            "{channel}"
        );
    }
}

/// The Windows root cause, pinned: a driveless rooted path is drive-relative
/// and refused; drive-letter paths, either slash, pass.
#[cfg(windows)]
#[test]
fn windows_needs_a_drive_and_accepts_both_slashes() {
    assert!(check(Kind::Reveal, &json!({"path": "/lib/a.wav"})).is_err());
    for ok in ["C:\\lib\\a.wav", "C:/lib/a.wav"] {
        assert!(
            matches!(check(Kind::Reveal, &json!({"path": ok})), Ok(Gesture::Reveal(_))),
            "{ok}"
        );
    }
}
