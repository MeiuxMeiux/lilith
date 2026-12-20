// SPDX-FileCopyrightText: 2026 Meiux Meiux LLC
// SPDX-License-Identifier: MIT OR Apache-2.0

//! Core starts on its own thread while the main thread builds the window (card
//! c-core-after-window). The page's address is fixed first: the token is the shell's
//! ([`new_token`]) and the port is bound on loopback here, once; that same socket is handed to
//! Core ([`CoreWiring::start`]), which serves on it once every route is registered: no rebind.
//! [`start_beside`] returns only when Core serves or has failed, and setup returns after it:
//! index.html is answered on the main thread (Tauri's app protocol), so no page script can run
//! against a half-started Core.

use std::net::{Ipv4Addr, TcpListener};
use std::sync::mpsc;

use serde::Serialize;

use crate::{AppId, CoreWiring};

/// What the page needs to reach Core. Serialised into the page verbatim.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CoreInfo {
    pub url: Option<String>,
    pub token: Option<String>,
    pub error: Option<String>,
}

/// 32 random bytes, hex. Lives only in memory for this launch.
pub fn new_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// `block_on` from any thread: on a runtime worker (an async command), where a bare one
/// panics "Cannot start a runtime from within a runtime", it runs on a scoped plain thread.
pub fn run_sync<F: std::future::Future<Output: Send> + Send>(fut: F) -> F::Output {
    if tauri::async_runtime::TokioHandle::try_current().is_err() {
        return tauri::async_runtime::block_on(fut);
    }
    let on_thread = || tauri::async_runtime::block_on(fut); // still blocks the caller: same order
    std::thread::scope(|scope| {
        scope.spawn(on_thread).join().unwrap_or_else(|p| std::panic::resume_unwind(p))
    })
}

type Done<W> = Result<<W as CoreWiring>::Started, String>;

/// A Core start in flight and the address the page is given before it serves.
pub struct Pending<W: CoreWiring> {
    planned: CoreInfo,
    done: mpsc::Receiver<Done<W>>,
}

/// Start Core beside `window`: `window` runs with the planned address while Core starts;
/// [`CoreWiring::after_window`] runs right after it. Returns the address Core really serves on
/// (or its error) and what `window` returned.
pub fn start_beside<W: CoreWiring, R>(
    id: &AppId,
    config: W::Config,
    token: String,
    core: &W,
    window: impl FnOnce(&CoreInfo) -> R,
) -> (CoreInfo, R) {
    alongside(
        begin_with::<W, _>(id, token, move |reserved| W::start(config, reserved)),
        core,
        window,
    )
}

/// The order itself: window first, Core's result after (an app's tests pin it).
pub fn alongside<W: CoreWiring, R>(
    pending: Pending<W>,
    core: &W,
    window: impl FnOnce(&CoreInfo) -> R,
) -> (CoreInfo, R) {
    let built = window(&pending.planned);
    core.after_window();
    (pending.finish(core), built)
}

/// Bind the port (the socket goes to Core), then run `start` on a thread
/// (`<log_tag>-core-start`). With no port to reserve (or no thread) it runs here first, the old
/// order, and the plan is its real result.
pub fn begin_with<W: CoreWiring, F>(id: &AppId, token: String, start: F) -> Pending<W>
where
    F: FnOnce(Option<TcpListener>) -> Done<W> + Send + 'static,
{
    let (tx, done) = mpsc::channel();
    let reserved = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).ok();
    let port = reserved.as_ref().and_then(|held| held.local_addr().ok()).map(|addr| addr.port());
    let (Some(port), Some(held)) = (port, reserved) else {
        let result = start(None);
        let planned = info_of::<W>(&result);
        let _ = tx.send(result);
        return Pending { planned, done };
    };
    let planned =
        CoreInfo { url: Some(format!("http://127.0.0.1:{port}")), token: Some(token), error: None };
    let job = std::sync::Arc::new(std::sync::Mutex::new(Some((start, held, tx))));
    let theirs = std::sync::Arc::clone(&job);
    let spawned = std::thread::Builder::new()
        .name(format!("{}-core-start", id.log_tag))
        .spawn(move || run_job(&theirs));
    if spawned.is_err() {
        eprintln!("{}: no thread for Core start; starting it before the window", id.log_tag);
        run_job(&job);
    }
    Pending { planned, done }
}

type Job<F, S> = std::sync::Mutex<Option<(F, TcpListener, mpsc::Sender<Result<S, String>>)>>;

fn run_job<S, F: FnOnce(Option<TcpListener>) -> Result<S, String>>(job: &Job<F, S>) {
    if let Some((start, held, tx)) = job.lock().unwrap_or_else(|p| p.into_inner()).take() {
        let _ = tx.send(start(Some(held)));
    }
}

fn info_of<W: CoreWiring>(result: &Done<W>) -> CoreInfo {
    match result {
        Ok(started) => W::info(started),
        Err(e) => CoreInfo { url: None, token: None, error: Some(e.clone()) },
    }
}

impl<W: CoreWiring> Pending<W> {
    /// Wait for Core, keep it in `core`, and return where it really serves.
    pub fn finish(self, core: &W) -> CoreInfo {
        let result = self
            .done
            .recv()
            .unwrap_or_else(|_| Err("Core start thread ended without a result".into()));
        let info = info_of::<W>(&result);
        if let Ok(started) = result {
            core.keep(started);
        }
        info
    }
}
