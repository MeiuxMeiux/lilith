//! Share revoke, owner-scoped: the creator, or a caller holding the manage permission
//! (`any`), may revoke a link. Anyone else is told `NotFound`, so ids do not leak.
//! Also the audit append used by mint and revoke.

use lilith_store::{params, AuditEvent, Conn};

use crate::share::{ShareError, Shares};

impl Shares {
    /// Revoke share `id` as `by` (`any` = may revoke anyone's). Idempotent on a revoked
    /// one (no second audit row); `NotFound` for an unknown id or someone else's link.
    pub fn revoke(&self, id: &str, by: &str, any: bool) -> Result<(), ShareError> {
        let now = (self.clock)();
        let found = self.store.write(|c| {
            let q = "SELECT created_by FROM echo_shares WHERE id = ?1";
            let Some((owner,)) = c.opt::<(String,)>(q, [id])? else {
                return Ok(false);
            };
            if owner != by && !any {
                return Ok(false);
            }
            let n = c.execute(
                "UPDATE echo_shares SET revoked_at = ?2 WHERE id = ?1 AND revoked_at IS NULL",
                params![id, now],
            )?;
            if n > 0 {
                let data = serde_json::json!({ "created_by": owner });
                self.record(c, by, "revoke", id, data.to_string())?;
            }
            Ok(true)
        })?;
        if found {
            Ok(())
        } else {
            Err(ShareError::NotFound)
        }
    }

    /// Append `echo.share.<action>` by `actor` on share `id` (no sink: nothing).
    pub(crate) fn record(
        &self,
        c: &Conn<'_>,
        actor: &str,
        action: &str,
        id: &str,
        data: String,
    ) -> lilith_store::Result<()> {
        let Some(sink) = &self.audit else {
            return Ok(());
        };
        let ev = AuditEvent {
            actor: actor.into(),
            action: format!("echo.share.{action}"),
            target: format!("echo_shares/{id}"),
            data,
        };
        sink(c, &ev)
    }
}
