//! Worker: kind -> handler, run one claimed job at a time.

use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use super::{Error, Job, Queue};

type Handler = Arc<dyn Fn(&Job) -> Result<(), String> + Send + Sync>;

/// What [`Worker::run_once`] did with the job it claimed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ran {
    pub id: String,
    pub kind: String,
    /// The handler returned `Ok`.
    pub ok: bool,
    /// The outcome was recorded (false if the lease was lost meanwhile).
    pub recorded: bool,
}

/// Runs jobs from a [`Queue`]. Cheap to clone, so one per thread is fine.
#[derive(Clone)]
pub struct Worker {
    queue: Queue,
    handlers: HashMap<String, Handler>,
    held: Vec<String>,
}

impl std::fmt::Debug for Worker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let kinds: Vec<&String> = self.handlers.keys().collect();
        f.debug_struct("Worker")
            .field("kinds", &kinds)
            .finish_non_exhaustive()
    }
}

impl Worker {
    pub fn new(queue: Queue) -> Self {
        Self {
            queue,
            handlers: HashMap::new(),
            held: Vec::new(),
        }
    }

    /// Handle `kind` with `f`; an `Err(text)` becomes the job's `last_error`.
    pub fn on(
        mut self,
        kind: &str,
        f: impl Fn(&Job) -> Result<(), String> + Send + Sync + 'static,
    ) -> Self {
        self.handlers.insert(kind.into(), Arc::new(f));
        self
    }

    /// Never claim jobs of these kinds (a disabled plugin's): they stay queued, attempts
    /// unchanged, until a worker without the hold claims them. Unknown kinds still fail.
    pub fn hold(mut self, kinds: impl IntoIterator<Item = String>) -> Self {
        self.held.extend(kinds);
        self
    }

    /// Claim and run one job. `None` when nothing is due (or every due kind is at its
    /// limit). A job with no handler, or whose handler panics, counts as a failure.
    pub fn run_once(&self) -> Result<Option<Ran>, Error> {
        let Some(job) = self.queue.claim_except(&self.held)? else {
            return Ok(None);
        };
        let result = match self.handlers.get(&job.kind) {
            None => Err(format!("no handler for kind {}", job.kind)),
            Some(h) => catch_unwind(AssertUnwindSafe(|| h(&job)))
                .unwrap_or_else(|_| Err("handler panicked".into())),
        };
        let recorded = match &result {
            Ok(()) => self.queue.complete(&job)?,
            Err(e) => self.queue.fail(&job, e)?,
        };
        Ok(Some(Ran {
            id: job.id,
            kind: job.kind,
            ok: result.is_ok(),
            recorded,
        }))
    }

    /// Run until nothing is due; returns how many jobs ran.
    pub fn drain(&self) -> Result<usize, Error> {
        let mut n = 0;
        while self.run_once()?.is_some() {
            n += 1;
        }
        Ok(n)
    }
}
