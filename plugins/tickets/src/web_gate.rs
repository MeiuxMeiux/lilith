//! The screenshot decode gate (SEC-T1): every shot decode/encode runs on
//! `spawn_blocking` holding one permit of a process-wide semaphore, so a few anonymous
//! clients cannot pin every async worker or stack up pixel buffers. A post that waits
//! longer than the gate's wait gets 503 `busy` with `Retry-After`.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// How long a post waits for a decode permit before it is told `busy`.
pub const DECODE_WAIT: Duration = Duration::from_secs(5);
/// `Retry-After` seconds on a `busy` answer.
pub const BUSY_RETRY_SECS: u64 = 5;

/// Default permits: half the CPUs, at least one.
pub fn default_permits() -> usize {
    std::thread::available_parallelism()
        .map_or(1, |n| n.get() / 2)
        .max(1)
}

static SHARED: LazyLock<Gate> = LazyLock::new(|| Gate::new(default_permits(), DECODE_WAIT));

/// A counting gate for blocking decode work; clones share the same permits.
#[derive(Debug, Clone)]
pub struct Gate {
    sem: Arc<Semaphore>,
    wait: Duration,
}

impl Gate {
    /// A private gate (tests, or a host that sizes its own); `permits` >= 1.
    pub fn new(permits: usize, wait: Duration) -> Self {
        Self {
            sem: Arc::new(Semaphore::new(permits.max(1))),
            wait,
        }
    }

    /// The one process-wide gate every [`super::TicketsWeb`] uses by default.
    pub fn shared() -> Self {
        SHARED.clone()
    }

    /// A permit, or `None` after waiting the gate's wait.
    pub async fn enter(&self) -> Option<OwnedSemaphorePermit> {
        let got = tokio::time::timeout(self.wait, self.sem.clone().acquire_owned()).await;
        got.ok()?.ok()
    }

    /// Permits free right now.
    pub fn free(&self) -> usize {
        self.sem.available_permits()
    }
}

impl super::TicketsWeb {
    /// The same web over another decode gate (tests; a host sizing its own).
    #[must_use]
    pub fn with_gate(mut self, gate: Gate) -> Self {
        self.gate = gate;
        self
    }
}

impl Default for Gate {
    fn default() -> Self {
        Self::shared()
    }
}
