//! Dry-run mode (SEC-M M6): a host-issued [`Ctx`] whose egress and bucket calls are
//! recorded as [`Intent`]s and refused with [`CapError::DryRun`]; the host ports are
//! never reached. Grant checks still run first, so a dry run surfaces the same denials
//! as a real call. Only [`Ctx::dry`] turns it on, and nothing turns it off.

use std::fmt;
use std::sync::Mutex;

use crate::caps::{CapError, Ctx};

#[cfg(test)]
#[path = "tests_dry.rs"]
mod tests;

/// One egress or bucket call a dry run would have made. Never holds headers, bodies or
/// a query string (they can carry credentials).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    Http {
        capability: String,
        method: String,
        /// Scheme, host and path only.
        url: String,
    },
    Put {
        bucket: String,
        key: String,
        bytes: usize,
    },
    Get {
        bucket: String,
        key: String,
    },
    Head {
        bucket: String,
        key: String,
    },
}

impl Intent {
    /// An HTTP intent; the URL is cut at the first `?` or `#`.
    pub fn http(capability: &str, method: &str, url: &str) -> Self {
        let url = url.split(['?', '#']).next().unwrap_or("").to_string();
        #[rustfmt::skip]
        return Intent::Http { capability: capability.into(), method: method.into(), url };
    }
}

impl fmt::Display for Intent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Intent::Http {
                capability,
                method,
                url,
            } => write!(f, "http {method} {url} ({capability})"),
            Intent::Put { bucket, key, bytes } => write!(f, "put {bucket}/{key} ({bytes} B)"),
            Intent::Get { bucket, key } => write!(f, "get {bucket}/{key}"),
            Intent::Head { bucket, key } => write!(f, "head {bucket}/{key}"),
        }
    }
}

/// Intents recorded by dry-run contexts, oldest first. The host owns it and drains it
/// with [`Intents::take`] once the call is done.
#[derive(Debug, Default)]
pub struct Intents {
    rows: Mutex<Vec<Intent>>,
}

impl Intents {
    pub fn new() -> Self {
        Self::default()
    }

    fn push(&self, i: Intent) {
        if let Ok(mut g) = self.rows.lock() {
            g.push(i);
        }
    }

    /// Every recorded intent, leaving none behind.
    pub fn take(&self) -> Vec<Intent> {
        self.rows
            .lock()
            .map_or(Vec::new(), |mut g| std::mem::take(&mut *g))
    }
}

impl<'a, H> Ctx<'a, H> {
    /// Host only: this context in dry-run mode. Egress and bucket calls record their
    /// intent on `intents` and return [`CapError::DryRun`]; no port is called.
    pub fn dry(mut self, intents: &'a Intents) -> Self {
        self.dry = Some(intents);
        self
    }

    /// True for a context made by [`Ctx::dry`].
    pub fn is_dry(&self) -> bool {
        self.dry.is_some()
    }

    /// In dry-run mode: record the intent and refuse. Otherwise a no-op.
    pub(super) fn dry_gate(&self, intent: impl FnOnce() -> Intent) -> Result<(), CapError> {
        let Some(rec) = self.dry else {
            return Ok(());
        };
        let i = intent();
        rec.push(i.clone());
        Err(CapError::DryRun(i))
    }
}
