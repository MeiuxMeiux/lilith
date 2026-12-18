//! W4-05d publish observer: an optional hook set once at wiring (`None` = no hook). It
//! runs after a publish commits (never inside the transaction) with the ids that went
//! live; it returns nothing, and a panic in it is caught, so it can never fail a publish.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Arc;

use super::Tree;

/// Called with the ids of nodes that just went live (one id, or each `publish_due` id).
pub type Observer = Arc<dyn Fn(&[String]) + Send + Sync>;

impl Tree {
    /// This tree with `observer` called after every successful publish.
    pub fn with_observer(mut self, observer: Observer) -> Self {
        self.observer = Some(observer);
        self
    }

    /// Tell the observer (if any) about `ids`; empty = no call.
    pub(super) fn notify(&self, ids: &[String]) {
        if let (Some(o), false) = (&self.observer, ids.is_empty()) {
            let _ = catch_unwind(AssertUnwindSafe(|| o(ids)));
        }
    }
}
