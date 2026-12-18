//! Host ports (clock, live RBAC) and the desk's log helpers: the transition log row and
//! the audit event (appended by the store handle's host sink) that commit with a change.

use std::sync::Arc;

use lilith_store::{params, AuditEvent};

use crate::desk::Desk;
use crate::error::{Error, Result};
use crate::tx::Tx;

/// Milliseconds since the Unix epoch (injected; tests never sleep).
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;
/// Live RBAC: does `member` hold `perm` right now (host: `rbac::can_on`)?
pub type Can = Arc<dyn Fn(&str, &str) -> bool + Send + Sync>;
/// What the host wires in.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // closures, never printed
pub struct Ports {
    pub clock: Clock,
    pub can: Can,
}

/// One logged move: `story` went `from` -> `to` by `act` (self-moves log edits, locks
/// and links).
pub(crate) struct Move<'a> {
    pub story: &'a str,
    pub act: &'a str,
    pub from: &'a str,
    pub to: &'a str,
    pub note: &'a str,
}

impl Desk {
    pub(crate) fn now(&self) -> i64 {
        (self.ports.clock)()
    }

    /// Refuse unless `actor` holds `perm` right now.
    pub(crate) fn need(&self, actor: &str, perm: &'static str) -> Result<()> {
        match (self.ports.can)(actor, perm) {
            true => Ok(()),
            false => Err(Error::Forbidden(perm)),
        }
    }

    /// Log `m` on `c` and stage its audit event (both commit or neither).
    pub(crate) fn record(&self, c: &Tx<'_, '_>, actor: &str, m: &Move<'_>) -> Result<()> {
        c.execute(
            "INSERT INTO desk_transitions (story_id, action, from_state, to_state, actor, note, at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![m.story, m.act, m.from, m.to, actor, m.note, self.now()],
        )?;
        let data = serde_json::json!({ "from": m.from, "to": m.to, "note": m.note }).to_string();
        let action = format!("desk.{}", m.act);
        c.audit(AuditEvent {
            actor: actor.into(),
            action,
            target: m.story.into(),
            data,
        })
    }

    /// Log a self-move (state unchanged) named `act`.
    pub(crate) fn note(
        &self,
        c: &Tx<'_, '_>,
        story: &str,
        st: &str,
        act: &str,
        actor: &str,
        note: &str,
    ) -> Result<()> {
        let m = Move {
            story,
            act,
            from: st,
            to: st,
            note,
        };
        self.record(c, actor, &m)
    }
}
