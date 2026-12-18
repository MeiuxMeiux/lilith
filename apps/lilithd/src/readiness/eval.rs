//! Running checks: a panic counts red; a needed id nobody registered is red.

use std::panic::{catch_unwind, AssertUnwindSafe};

use super::{Check, Status, Switch};
use crate::state::AppState;

/// Run one check; a panic counts red.
pub(super) fn run(st: &AppState, c: &Check) -> Status {
    let v = catch_unwind(AssertUnwindSafe(|| (c.run)(st)))
        .unwrap_or_else(|_| Err("The check failed to run.".into()));
    let reason = v.clone().err().unwrap_or_default();
    Status {
        id: c.id.clone(),
        label: c.label.clone(),
        fix: c.fix.clone(),
        ok: v.is_ok(),
        reason,
    }
}

/// The checks switch `s` needs that are red now (an unknown id is red).
pub fn red(s: &Switch, now: &[Status]) -> Vec<Status> {
    let find = |id: &String| now.iter().find(|c| &c.id == id).cloned();
    let needs = s
        .needs
        .iter()
        .map(|id| find(id).unwrap_or_else(|| missing(id)));
    needs.filter(|c| !c.ok).collect()
}

/// A needed id nobody registered: red.
fn missing(id: &str) -> Status {
    let reason = "No plugin vouches for this check.".to_string();
    Status {
        id: id.into(),
        label: id.into(),
        fix: String::new(),
        ok: false,
        reason,
    }
}
