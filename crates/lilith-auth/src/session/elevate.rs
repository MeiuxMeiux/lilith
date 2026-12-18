//! Step-up, explicit rotation and sign-out on a presented token.

use lilith_store::{Store, Ulid};

use super::rows::live_by_token;
use super::{in_tx, Error, Issued, Result, Sessions};
use crate::webauthn::SignIn;

impl Sessions {
    /// Record a fresh passkey assertion (from `Passkeys::finish_sign_in`) on the session
    /// and rotate its token. The assertion must belong to the session's user.
    pub fn step_up(&self, store: &Store, token: &str, who: SignIn) -> Result<Issued> {
        let (s, grace) = self.resolve_graced(store, token)?;
        if grace {
            return Err(Error::Grace);
        }
        if s.user != who.user {
            return Err(Error::WrongUser);
        }
        let now = self.now();
        in_tx(store, |c| {
            let created: (i64,) = c.one("SELECT created_ms FROM sessions WHERE id = ?1", [s.id])?;
            c.execute(
                "UPDATE sessions SET step_up_ms = ?2 WHERE id = ?1",
                (s.id, now),
            )?;
            self.rotate(c, s.id, created.0, now)
        })
    }

    /// Setup only (BETA-E2E-01b): the owner's first passkey ceremony (registration with
    /// user verification) is itself a fresh proof, so the session minted from it in the
    /// same request starts stepped up. Only an unstepped, live session is marked.
    pub fn mark_setup_step_up(&self, store: &Store, id: Ulid) -> Result<()> {
        let now = self.now();
        in_tx(store, |c| {
            c.execute(
                "UPDATE sessions SET step_up_ms = ?2
                 WHERE id = ?1 AND revoked_ms IS NULL AND step_up_ms IS NULL",
                (id, now),
            )?;
            Ok(())
        })
    }

    /// Rotate the presented session now (call after a privilege change in this request).
    pub fn rotate_now(&self, store: &Store, token: &str) -> Result<Issued> {
        let (s, grace) = self.resolve_graced(store, token)?;
        if grace {
            return Err(Error::Grace);
        }
        if let Some(i) = s.rotated {
            return Ok(i);
        }
        let now = self.now();
        in_tx(store, |c| {
            let created: (i64,) = c.one("SELECT created_ms FROM sessions WHERE id = ?1", [s.id])?;
            self.rotate(c, s.id, created.0, now)
        })
    }

    /// End the presented session. Unknown tokens are a no-op.
    pub fn sign_out(&self, store: &Store, token: &str) -> Result<()> {
        let now = self.now();
        in_tx(store, |c| {
            if let Some(l) = live_by_token(c, token, now)? {
                let id = l.id;
                c.execute(
                    "UPDATE sessions SET revoked_ms = ?2 WHERE id = ?1",
                    (id, now),
                )?;
            }
            Ok(())
        })
    }
}
