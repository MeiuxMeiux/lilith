//! SEC1-HEAVY-BLOCKING (SECURITY-REVIEW-1 U4/U14/P6): pack install, font upload and
//! plugin switches run on the blocking pool behind one small in-flight budget, never on
//! an async worker. Past the budget the answer is 503 `busy` with `Retry-After`; nothing
//! queues. The budget hangs on `AppState` (one per app, so test apps never share it).
//! The permit moves into the blocking closure, so it is released when the work ends
//! (success, failure or panic), not when the client goes away.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::Response;

use crate::state::{err, internal};

/// Heavy admin jobs allowed at once per app (owner/admin only, behind step-up).
pub const BUDGET: usize = 2;
/// Seconds a refused caller should wait before trying again.
pub const RETRY_AFTER: &str = "5";

/// One app's in-flight count; clones share it.
#[derive(Debug, Clone, Default)]
pub struct Budget(Arc<AtomicUsize>);

/// One slot of a budget; dropping it gives the slot back.
#[derive(Debug)]
pub struct Permit(Arc<AtomicUsize>);

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

impl Budget {
    /// Take a slot when one is free (never waits).
    pub fn try_permit(&self) -> Option<Permit> {
        self.0
            .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < BUDGET).then_some(n + 1)
            })
            .ok()
            .map(|_| Permit(self.0.clone()))
    }

    /// Slots in use right now.
    pub fn in_flight(&self) -> usize {
        self.0.load(Ordering::Acquire)
    }

    /// Run `f` on the blocking pool under one permit; `Err` is the response to send
    /// (503 past the budget, 500 if `f` panicked).
    pub async fn run<T, F>(&self, f: F) -> Result<T, Response>
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        let Some(p) = self.try_permit() else {
            return Err(busy());
        };
        let job = move || {
            let _held = p;
            f()
        };
        tokio::task::spawn_blocking(job).await.map_err(internal)
    }
}

/// [`Budget::run`] for a job that already builds its response (takes the budget by
/// value so the job may move the whole state).
pub async fn respond<F>(budget: Budget, f: F) -> Response
where
    F: FnOnce() -> Response + Send + 'static,
{
    budget.run(f).await.unwrap_or_else(|r| r)
}

/// 503 `busy` with `Retry-After`.
pub fn busy() -> Response {
    let mut r = err(StatusCode::SERVICE_UNAVAILABLE, "busy");
    let wait = HeaderValue::from_static(RETRY_AFTER);
    r.headers_mut().insert(header::RETRY_AFTER, wait);
    r
}
