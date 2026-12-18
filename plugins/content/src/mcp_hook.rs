//! W7-04e publish hook for `pages.set_status`: ids that went live are noted inside the
//! call (only on success, never on a dry run) and handed to the host's publish
//! [`Observer`] from `PluginTool::after_tx`, once the call's transaction has closed.
//!
//! Pending ids live in one `Mutex<Vec<String>>` on the tool, not per thread (async tasks
//! can move threads). Two concurrent calls may drain each other's ids, and a commit that
//! fails after a successful call still fires; both are harmless because the observer
//! (lilithd's `IndexQueue::published`) re-reads the store and keeps visible pages only.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, PoisonError};

use crate::tree::Observer;

/// The optional observer plus the ids waiting for `after_tx`.
pub(crate) struct Hook {
    observer: Option<Observer>,
    pending: Mutex<Vec<String>>,
}

impl Hook {
    pub(crate) fn new(observer: Option<Observer>) -> Self {
        Self {
            observer,
            pending: Mutex::new(Vec::new()),
        }
    }

    /// Remember `id` for the next [`Hook::fire`] (no observer = nothing kept).
    pub(crate) fn note(&self, id: &str) {
        if self.observer.is_some() {
            let mut p = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            p.push(id.to_string());
        }
    }

    /// Hand every pending id to the observer (empty = no call). A panic in the observer
    /// is caught: it never fails the call.
    pub(crate) fn fire(&self) {
        let Some(o) = &self.observer else { return };
        let ids = {
            let mut p = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *p)
        };
        if !ids.is_empty() {
            let _ = catch_unwind(AssertUnwindSafe(|| o(&ids)));
        }
    }
}
