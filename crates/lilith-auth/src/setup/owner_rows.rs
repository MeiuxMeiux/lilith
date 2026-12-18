//! Co-owner rows: the audit step and a pending owner removal.

use lilith_store::{Conn, Ulid};

use super::super::{Event, Result};

/// One co-owner audit step; `id` is the owner invite or the removal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OwnerStep {
    pub step: &'static str,
    pub actor: Option<Ulid>,
    pub user: Option<Ulid>,
    pub id: Ulid,
}

impl OwnerStep {
    pub(crate) fn event(step: &'static str, actor: Ulid, user: Option<Ulid>, id: Ulid) -> Event {
        let actor = Some(actor);
        Event::OwnerStep(Self {
            step,
            actor,
            user,
            id,
        })
    }
}

/// A pending owner removal, as shown to owners and to its target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Removal {
    pub id: Ulid,
    pub actor: Ulid,
    pub target: Ulid,
    pub to_role: String,
    pub due_ms: i64,
}

pub(super) fn pending(c: &Conn<'_>, target: Ulid) -> Result<Option<Removal>> {
    let row: Option<(Ulid, Ulid, String, i64)> = c.opt(
        "SELECT id, actor, to_role, due_ms FROM owner_removals
         WHERE target = ?1 AND cancelled_ms IS NULL AND done_ms IS NULL",
        [target],
    )?;
    Ok(row.map(|(id, actor, to_role, due_ms)| Removal {
        id,
        actor,
        target,
        to_role,
        due_ms,
    }))
}
