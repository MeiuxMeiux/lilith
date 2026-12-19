//! What the supervisor reports to the tray. The token and setup link live here, in
//! memory only; `Debug` prints whether they are set, never their value.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Phase {
    /// Not spawned yet, or waiting out a backoff before the next start.
    #[default]
    Starting,
    /// A child is alive (the tray probes /health for green).
    Up,
    Stopped,
}

/// What the tray shows. The token and link live here, in memory only.
#[derive(Clone, Default)]
pub struct Status {
    pub phase: Phase,
    pub pid: Option<u32>,
    /// Children spawned so far (1 = first boot; more = restarts).
    pub starts: u32,
    pub token: Option<String>,
    pub setup: Option<String>,
    pub last_exit: Option<String>,
}

impl std::fmt::Debug for Status {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let set = |o: &Option<String>| if o.is_some() { "<set>" } else { "<none>" };
        f.debug_struct("Status")
            .field("phase", &self.phase)
            .field("pid", &self.pid)
            .field("starts", &self.starts)
            .field("token", &set(&self.token))
            .field("setup", &set(&self.setup))
            .field("last_exit", &self.last_exit)
            .finish()
    }
}

#[derive(Default)]
pub(super) struct Shared {
    pub(super) status: Mutex<Status>,
    pub(super) wake: Condvar,
    pub(super) stop: AtomicBool,
}

impl Shared {
    pub(super) fn lock(&self) -> MutexGuard<'_, Status> {
        self.status.lock().unwrap_or_else(|p| p.into_inner())
    }
    /// Sleeps up to `d`; returns early (true) once stop is asked.
    pub(super) fn nap(&self, d: Duration) -> bool {
        let g = self.lock();
        let _ = self
            .wake
            .wait_timeout_while(g, d, |_| !self.stop.load(Ordering::SeqCst));
        self.stop.load(Ordering::SeqCst)
    }
}
