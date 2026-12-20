// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Stopping Core at exit, bounded. A shutdown that never ends (a boot still starting
//! sidecars, an event socket that never closes) must not keep the process alive after
//! its window is gone: each step gets [`STEP_LIMIT`], then exit goes on without it.
//! Each step is marked on stderr (launch.err) and in the diagnostics log. The app
//! owns the step list (its Core wiring); this module bounds and marks each step.

use std::future::Future;
use std::sync::mpsc;
use std::time::Duration;

use crate::AppId;

/// How long each shutdown step may take before exit goes on without it.
pub const STEP_LIMIT: Duration = Duration::from_secs(5);

/// One exit step, on stderr and in the diagnostics log.
pub fn mark(id: &AppId, step: &str) {
    eprintln!("{}: exit: {step}", id.log_tag);
    tracing::info!(step, "exit");
}

/// Run `step` to its end on its own thread, waiting at most `limit` for it. True when it
/// finished; on time out it is left running (the process is exiting) and a warning names it.
pub fn bounded<F: Future<Output = ()> + Send + 'static>(
    id: &AppId,
    what: &str,
    limit: Duration,
    step: F,
) -> bool {
    let tag = id.log_tag;
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new().name(format!("{tag}-exit-{what}")).spawn(move || {
        tauri::async_runtime::block_on(step);
        let _ = tx.send(());
    });
    if let Err(e) = spawned {
        eprintln!("{tag}: exit: {what} not run (no thread: {e})");
        tracing::warn!(step = what, error = %e, "exit step not run");
        return false;
    }
    match rx.recv_timeout(limit) {
        Ok(()) => true,
        Err(_) => {
            eprintln!(
                "{tag}: exit: {what} timed out after {} ms; exiting without it",
                limit.as_millis()
            );
            tracing::warn!(step = what, limit_ms = limit.as_millis() as u64, "exit step timed out");
            false
        }
    }
}
