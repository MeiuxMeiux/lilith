//! One call's transaction (SEC-M M7). Read-only tools get a read transaction. Mutating
//! tools get a write transaction that commits only for a successful non-dry-run call,
//! and that call's audit row is appended inside it: the effect and its row commit
//! together, and a failed append rolls the effect back (fail closed).

use std::sync::Arc;

use lilith_store::{Conn, Error as StoreError};

use super::{Entry, Server};
use crate::tool::{Call, Outcome, Tool, ToolError};

/// The tool's result, and whether its audit row already committed with it.
pub(super) type Ran = (Result<Outcome, ToolError>, bool);

/// The audit outcome of a tool result.
fn outcome_of(r: &Result<Outcome, ToolError>) -> &'static str {
    match r {
        Ok(Outcome::Done(_)) => "ok",
        Ok(Outcome::NeedsHuman(_)) => "needs_human",
        Err(_) => "tool_error",
    }
}

impl Server {
    /// Run `tool` for `call`; `entry` is the audit row so far. `Err` is the in-tx audit
    /// failure (the transaction rolled back, nothing of the call remains).
    pub(super) fn run(
        &self,
        tool: &Arc<dyn Tool>,
        call: &Call<'_>,
        entry: &Entry,
    ) -> Result<Ran, String> {
        let mut out = None;
        let mut audit_err = None;
        let commit = tool.spec().mutating && !call.dry_run;
        let done = if tool.spec().mutating {
            self.store.write(|c: &Conn<'_>| {
                let r = tool.call(c, call);
                let mut keep = commit && r.is_ok();
                if keep {
                    let e = Entry {
                        outcome: outcome_of(&r),
                        ..entry.clone()
                    };
                    if let Err(m) = self.audit.record_on(c, &e) {
                        (audit_err, keep) = (Some(m), false);
                    }
                }
                out = Some(r);
                match keep {
                    true => Ok(()),
                    false => Err(StoreError::Refused("rolled back".into())),
                }
            })
        } else {
            self.store.read(|c: &Conn<'_>| {
                out = Some(tool.call(c, call));
                Ok(())
            })
        };
        if let Some(m) = audit_err {
            return Err(m);
        }
        let in_tx = commit && done.is_ok();
        let r = match (out, done) {
            (Some(Err(e)), _) => Err(e),
            (Some(Ok(o)), Ok(())) => Ok(o),
            (Some(Ok(o)), Err(_)) if !commit => Ok(o),
            (_, Err(e)) => Err(ToolError::Store(e)),
            (None, Ok(())) => Err(ToolError::Refused("no result".into())),
        };
        Ok((r, in_tx))
    }
}
