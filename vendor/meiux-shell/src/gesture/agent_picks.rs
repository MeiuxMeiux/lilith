// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Feature `agent-picks` (dev builds only; lib.rs refuses a release build):
//! an agent-driven app answers its file dialogs from a queue, because a
//! scenario cannot drive a native dialog. `MEIUX_AGENT_PICKS=<abs file>` names
//! a text file of paths, one per line; each PickFile / PickFolder / SaveFile
//! pops the first line as the picked path. Unset: the real dialog runs. An
//! empty queue, a relative path or a missing path (SaveFile: missing parent
//! dir) answers cancelled with one stderr line. Never panics. Core still
//! checks the picked path as it would a person's pick.

use std::path::Path;

use super::{Gesture, Report};

/// The queue variable. Not a per-app name: adding one to `AppId` would change
/// the shell's public API.
pub const VAR: &str = "MEIUX_AGENT_PICKS";

/// None: not a file dialog, or the variable is unset (the real dialog runs).
pub(super) fn answer(gesture: &Gesture) -> Option<Report> {
    let save = match gesture {
        Gesture::PickFile(_) | Gesture::PickFolder(_) => false,
        Gesture::SaveFile(_) => true,
        _ => return None,
    };
    let queue = std::env::var_os(VAR)?;
    Some(pop(Path::new(&queue), save))
}

/// Take the queue's first non-empty line and answer it as the picked path.
pub(super) fn pop(queue: &Path, save: bool) -> Report {
    let picked = match take_first(queue) {
        Ok(Some(line)) => line,
        Ok(None) => return cancel("queue is empty"),
        Err(e) => return cancel(&format!("queue {}: {e}", queue.display())),
    };
    let path = Path::new(&picked);
    let usable = if save { path.parent().is_some_and(Path::is_dir) } else { path.exists() };
    if !path.is_absolute() {
        return cancel(&format!("{picked}: not an absolute path"));
    }
    if !usable {
        return cancel(&format!("{picked}: does not exist"));
    }
    Report { paths: Some(vec![picked]), ..Report::done() }
}

fn take_first(queue: &Path) -> std::io::Result<Option<String>> {
    let text = std::fs::read_to_string(queue)?;
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let Some(first) = lines.next() else { return Ok(None) };
    let rest: String = lines.map(|l| format!("{l}\n")).collect();
    std::fs::write(queue, rest)?;
    Ok(Some(first.to_owned()))
}

fn cancel(why: &str) -> Report {
    eprintln!("agent-picks: cancelled: {why}");
    Report::cancelled()
}

#[cfg(test)]
mod tests {
    use super::{pop, Report};
    use crate::gesture::Outcome;

    fn queue(name: &str, body: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("meiux-agent-picks-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(name);
        std::fs::write(&file, body).unwrap();
        file
    }

    fn picked(report: &Report) -> Option<&str> {
        report.paths.as_ref().and_then(|p| p.first()).map(String::as_str)
    }

    #[test]
    fn pops_in_order_then_cancels_when_empty() {
        let dir = std::env::temp_dir();
        let a = dir.to_string_lossy().into_owned();
        let save = dir.join("new-file.json").to_string_lossy().into_owned();
        let q = queue("order.txt", &format!("{a}\n\n{save}\n"));
        let first = pop(&q, false);
        assert_eq!((first.outcome, picked(&first)), (Outcome::Done, Some(a.as_str())));
        let second = pop(&q, true);
        assert_eq!(picked(&second), Some(save.as_str()), "SaveFile: parent exists");
        assert_eq!(pop(&q, false).outcome, Outcome::Cancelled, "empty queue");
    }

    #[test]
    fn refuses_relative_and_missing_paths_and_a_missing_queue() {
        let q = queue("bad.txt", "relative/one.wav\n/no/such/meiux/file.wav\n");
        let relative = pop(&q, false);
        assert_eq!((relative.outcome, relative.paths), (Outcome::Cancelled, None));
        assert_eq!(pop(&q, false).outcome, Outcome::Cancelled, "missing file");
        let gone = std::env::temp_dir().join("meiux-agent-picks-none/q.txt");
        assert_eq!(pop(&gone, false).outcome, Outcome::Cancelled, "missing queue");
    }
}
