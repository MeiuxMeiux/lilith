//! Demoting another owner is never immediate (a stolen session must not lock the other
//! owner out): a live owner with `users.manage`, stepped up, starts it; a live owner,
//! stepped up again, applies it after [`OWNER_REMOVAL_DELAY_MS`] (24 h). Meanwhile the
//! target sees it and the target or the starter can cancel. rbac's last-owner guard runs
//! at apply. Every step is audited as [`super::Event::OwnerStep`].

use lilith_store::{Conn, Store, Ulid};

use super::ceremony::in_tx;
use super::{AuditHook, Error, RbacBridge, Result, Setup};
use crate::rbac::{self, Error as RbacError, OWNER};

/// How long a started owner removal waits before it can be applied: 24 hours.
pub const OWNER_REMOVAL_DELAY_MS: i64 = 24 * 60 * 60 * 1000;

#[path = "owner_rows.rs"]
mod rows;
use rows::pending;
pub use rows::{OwnerStep, Removal};

fn must_owner(c: &Conn<'_>, actor: Ulid) -> Result<()> {
    rbac::authorize(c, actor, "users.manage")?;
    if rbac::role_of(c, actor)? != OWNER {
        return Err(RbacError::OwnerOnly.into());
    }
    Ok(())
}

impl Setup {
    /// The pending removal of `target`, if any (callers gate who may read it).
    pub fn owner_removal(&self, store: &Store, target: Ulid) -> Result<Option<Removal>> {
        store.read(|c| Ok(pending(c, target)))?
    }

    /// Start demoting owner `target` to `to_role`; applicable after the delay.
    pub fn start_owner_removal(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        (actor, stepped_up): (Ulid, bool),
        target: Ulid,
        to_role: &str,
    ) -> Result<Removal> {
        if !stepped_up {
            return Err(Error::StepUp);
        }
        let now = self.now();
        in_tx(store, |c| {
            must_owner(c, actor)?;
            if target == actor || rbac::role_of(c, target)? != OWNER {
                return Err(RbacError::Invalid("target must be another owner".into()).into());
            }
            if to_role == OWNER
                || c.opt::<(String,)>("SELECT name FROM roles WHERE name = ?1", [to_role])?
                    .is_none()
            {
                return Err(RbacError::UnknownRole(to_role.into()).into());
            }
            if pending(c, target)?.is_some() {
                return Err(Error::RemovalPending);
            }
            let r = Removal {
                id: Ulid::new(),
                actor,
                target,
                to_role: to_role.into(),
                due_ms: now + OWNER_REMOVAL_DELAY_MS,
            };
            c.execute(
                "INSERT INTO owner_removals (id, actor, target, to_role, created_ms, due_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (r.id, actor, target, &r.to_role, now, r.due_ms),
            )?;
            hook.record(
                c,
                &OwnerStep::event("removal_started", actor, Some(target), r.id),
            )?;
            Ok(r)
        })
    }

    /// Cancel the pending removal of `target`; only the target or its starter may.
    pub fn cancel_owner_removal(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        actor: Ulid,
        target: Ulid,
    ) -> Result<()> {
        let now = self.now();
        in_tx(store, |c| {
            let r = pending(c, target)?.ok_or(Error::Unknown)?;
            if actor != target && actor != r.actor {
                return Err(RbacError::OwnerOnly.into());
            }
            let sql =
                "UPDATE owner_removals SET cancelled_ms = ?2, cancelled_by = ?3 WHERE id = ?1";
            c.execute(sql, (r.id, now, actor))?;
            Ok(hook.record(
                c,
                &OwnerStep::event("removal_cancelled", actor, Some(target), r.id),
            )?)
        })
    }

    /// Apply a due removal: a live owner, freshly stepped up; rbac re-checks the owner
    /// rules (never the last owner).
    pub fn apply_owner_removal(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        (actor, stepped_up): (Ulid, bool),
        target: Ulid,
    ) -> Result<()> {
        if !stepped_up {
            return Err(Error::StepUp);
        }
        let now = self.now();
        in_tx(store, |c| {
            must_owner(c, actor)?;
            let r = pending(c, target)?.ok_or(Error::Unknown)?;
            if now < r.due_ms {
                return Err(Error::RemovalNotDue);
            }
            rbac::set_role(c, &RbacBridge(hook), actor, target, &r.to_role)?;
            c.execute(
                "UPDATE owner_removals SET done_ms = ?2 WHERE id = ?1",
                (r.id, now),
            )?;
            Ok(hook.record(
                c,
                &OwnerStep::event("removal_done", actor, Some(target), r.id),
            )?)
        })
    }
}
