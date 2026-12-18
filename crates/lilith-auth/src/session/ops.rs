//! Issue, resolve, rotate, step up and sign out.

use lilith_store::{Conn, Store, Ulid};

use super::privilege::privilege;
use super::rows::{live_by_token, Live};
use super::token::{csrf_for, hash, new_token, set_cookie};
use super::{in_tx, Error, Issued, Result, Session, Sessions};
use crate::webauthn::SignIn;

impl Sessions {
    fn issued(&self, id: Ulid, token: String, created_ms: i64, now: i64) -> Issued {
        let left_s = (created_ms + self.policy.absolute_ms - now).max(0) / 1000;
        Issued {
            id,
            csrf: csrf_for(&token),
            cookie: set_cookie(&token, left_s),
            token,
        }
    }

    /// Swap the token of session `id`. The old token keeps matching for
    /// [`Policy::grace_ms`](super::Policy::grace_ms) as a grace token (SEC-A12), which
    /// ends any earlier grace token at once.
    pub(super) fn rotate(
        &self,
        c: &Conn<'_>,
        id: Ulid,
        created_ms: i64,
        now: i64,
    ) -> Result<Issued> {
        let token = new_token()?;
        c.execute(
            "UPDATE sessions SET prev_token_hash = token_hash, prev_until_ms = ?4,
             token_hash = ?2, rotated_ms = ?3 WHERE id = ?1",
            (id, hash(&token), now, now + self.policy.grace_ms.max(0)),
        )?;
        Ok(self.issued(id, token, created_ms, now))
    }

    /// Start a session after a passkey sign-in. A `previous` session presented with the
    /// sign-in request is revoked, so a planted (fixated) token never gains rights.
    pub fn sign_in(
        &self,
        store: &Store,
        who: SignIn,
        label: &str,
        previous: Option<&str>,
    ) -> Result<Issued> {
        in_tx(store, |c| self.sign_in_on(c, who, label, previous))
    }

    /// [`Sessions::sign_in`] on the caller's open write transaction `c`.
    pub(crate) fn sign_in_on(
        &self,
        c: &Conn<'_>,
        who: SignIn,
        label: &str,
        previous: Option<&str>,
    ) -> Result<Issued> {
        let now = self.now();
        let label: String = label.chars().take(64).collect();
        if let Some(Live { id: old, .. }) = previous
            .map(|t| live_by_token(c, t, now))
            .transpose()?
            .flatten()
        {
            c.execute(
                "UPDATE sessions SET revoked_ms = ?2 WHERE id = ?1",
                (old, now),
            )?;
        }
        let privilege = privilege(c, who.user, now)?.ok_or(Error::Unknown)?;
        let (id, token) = (Ulid::new(), new_token()?);
        c.execute(
            "INSERT INTO sessions (id, user_id, token_hash, privilege, label, created_ms,
             rotated_ms, last_seen_ms) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6, ?6)",
            (id, who.user, hash(&token), privilege, label, now),
        )?;
        Ok(self.issued(id, token, now, now))
    }

    /// Resolve a presented token for one request: checks revocation, removal, idle and
    /// absolute expiry, touches `last_seen_ms`, and rotates (clearing step-up) when the
    /// user's live privileges differ from those the session was issued under.
    /// A grace token (SEC-A12) resolves without rotating and without step-up.
    pub fn resolve(&self, store: &Store, token: &str) -> Result<Session> {
        self.resolve_graced(store, token).map(|(s, _)| s)
    }

    /// [`Sessions::resolve`], also saying whether `token` rode its grace window.
    pub(super) fn resolve_graced(&self, store: &Store, token: &str) -> Result<(Session, bool)> {
        let now = self.now();
        in_tx(store, |c| {
            let Live {
                id,
                user,
                privilege: stored,
                created,
                seen,
                step_up,
                grace,
            } = live_by_token(c, token, now)?.ok_or(Error::Unknown)?;
            if now >= created + self.policy.absolute_ms {
                return Err(Error::Absolute);
            }
            if now >= seen + self.policy.idle_ms {
                return Err(Error::Idle);
            }
            let live = privilege(c, user, now)?.ok_or(Error::Unknown)?;
            let (rotated, step_up) = if grace {
                // A grace token never rotates again and never carries step-up.
                if live != stored {
                    return Err(Error::Unknown);
                }
                (None, None)
            } else if live != stored {
                c.execute(
                    "UPDATE sessions SET privilege = ?2, step_up_ms = NULL WHERE id = ?1",
                    (id, &live),
                )?;
                (Some(self.rotate(c, id, created, now)?), None)
            } else {
                (None, step_up)
            };
            c.execute(
                "UPDATE sessions SET last_seen_ms = ?2 WHERE id = ?1",
                (id, now),
            )?;
            let presented_csrf = csrf_for(token);
            let s = Session {
                id,
                user,
                now_ms: now,
                step_up_ms: step_up,
                presented_csrf,
                rotated,
            };
            Ok((s, grace))
        })
    }
}
