//! Tx-bound mode (card X12-01b): a host-issued [`Ctx`] re-bound to the host's open
//! transaction, so the host decides commit or rollback (MCP dry runs always roll back).
//!
//! Same checks as the store mode (statement kind, owned tables, grants). Denial audit
//! rows cannot be written inside the transaction (they would roll back with it, and a
//! second connection would wait on the write lock), so they queue on a [`Deferred`] the
//! host owns outside the transaction and flushes once it has closed, whatever the
//! outcome. Only [`Ctx::bound`] makes one: it starts from a `Ctx` the host already issued
//! and keeps its grants and ports, so it can narrow where SQL runs but never widen access.

use std::sync::Mutex;

use lilith_store::{Conn, Store};

use crate::caps::{AuditSink, Ctx, Ports, DENIED_ACTION};

/// Where a `Ctx` runs its SQL.
pub(super) enum Db<'a> {
    /// Each call is its own transaction on the store (the default).
    Store(&'a Store),
    /// Calls run on the host's open transaction; denials queue on the `Deferred`.
    Tx(&'a Conn<'a>, &'a Deferred),
}

/// One queued denial row: actor, target, data (action is always [`DENIED_ACTION`]).
type Row = (String, String, String);

/// Denial audit rows waiting for the host's transaction to close.
#[derive(Debug, Default)]
pub struct Deferred {
    rows: Mutex<Vec<Row>>,
}

impl Deferred {
    pub fn new() -> Self {
        Self::default()
    }

    pub(super) fn push(&self, actor: &str, target: &str, data: &str) -> Result<(), String> {
        let mut g = self.rows.lock().map_err(|_| "deferred audit poisoned")?;
        g.push((actor.into(), target.into(), data.into()));
        Ok(())
    }

    /// Rows still queued.
    pub fn len(&self) -> usize {
        self.rows.lock().map_or(0, |g| g.len())
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Append every queued row to `sink`, oldest first; call after the transaction has
    /// closed (committed or rolled back). Rows that fail stay queued for the next flush.
    pub fn flush(&self, sink: &dyn AuditSink) -> Result<usize, String> {
        let mut g = self.rows.lock().map_err(|_| "deferred audit poisoned")?;
        let mut done = 0;
        while let Some((actor, target, data)) = g.first() {
            sink.append(actor, DENIED_ACTION, target, data)?;
            g.remove(0);
            done += 1;
        }
        Ok(done)
    }
}

impl<H> Ctx<'_, H> {
    /// Host only: this context's grants and ports, with SQL on `conn` (the host's open
    /// transaction) and denial rows queued on `deferred` until the host flushes it.
    /// Plugins are handed the result; they never see `conn`.
    pub fn bound<'b>(&'b self, conn: &'b Conn<'b>, deferred: &'b Deferred) -> Ctx<'b, H> {
        let ports = Ports {
            audit: self.ports.audit,
            secrets: self.ports.secrets,
            egress: self.ports.egress,
            buckets: self.ports.buckets,
        };
        Ctx {
            grants: self.grants.clone(),
            db: Db::Tx(conn, deferred),
            ports,
            dry: self.dry,
        }
    }

    /// True for a context made by [`Ctx::bound`].
    pub fn is_bound(&self) -> bool {
        matches!(self.db, Db::Tx(..))
    }
}
