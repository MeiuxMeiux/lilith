//! Step 2: the browser page approves with a passkey assertion made just now.

use lilith_store::{params, Store, Ulid};

use super::start::{code_hash, new_token, request_hash, well_formed};
use super::{in_tx, AppHandoff, AuditHook, Error, Event, Result, REDIRECT};
use crate::webauthn::SignIn;

impl AppHandoff {
    /// Approve `request` as `who`: the result of a passkey assertion finished for this very
    /// call, never an existing session. Returns the app link carrying the one-time code.
    /// Works once per request.
    pub fn approve(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        request: &str,
        who: SignIn,
    ) -> Result<String> {
        if !well_formed(request) {
            return Err(Error::Invalid);
        }
        let (now, code) = (self.now(), new_token()?);
        in_tx(store, |c| {
            let (handoff,): (Ulid,) = c
                .opt(
                    "SELECT id FROM app_handoffs WHERE request_hash = ?1
                     AND code_hash IS NULL AND used_ms IS NULL AND expires_ms > ?2",
                    params![request_hash(request), now],
                )?
                .ok_or(Error::Invalid)?;
            c.execute(
                "UPDATE app_handoffs SET user_id = ?2, passkey_id = ?3, code_hash = ?4,
                 code_expires_ms = ?5 WHERE id = ?1",
                params![
                    handoff,
                    who.user,
                    who.passkey,
                    code_hash(&code),
                    now + self.policy.code_ttl_ms
                ],
            )?;
            let ev = Event::Approved {
                handoff,
                user: who.user,
                device: who.passkey,
            };
            hook.record(c, &ev)?;
            Ok(())
        })?;
        Ok(format!("{REDIRECT}?code={code}"))
    }
}
