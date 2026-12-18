//! The live sign-up switch and the public passkey sign-up ceremony.

use lilith_store::{Store, Ulid};

use super::gate::{clean_email, reclaim, signups_open};
use super::handle::{self, Handle};
use super::MEMBER;
use super::{clean_line, in_tx, AuditHook, Error, Event, Members, Result};
use crate::webauthn::{CreationChallengeResponse, RegisterPublicKeyCredential};

/// What a visitor submits to sign up. `email` is optional and never echoed in audit.
#[derive(Debug, Clone, Default)]
pub struct SignUp {
    pub handle: String,
    pub display_name: String,
    pub email: Option<String>,
}

impl Members {
    /// Start a public sign-up: refuses unless sign-up is open, checks the handle, creates
    /// a `member` user with a pending profile, and starts the passkey registration.
    pub fn start_signup(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        form: &SignUp,
    ) -> Result<(Ulid, CreationChallengeResponse)> {
        let Handle { handle, skeleton } = handle::parse(&form.handle)?;
        let name = clean_line(&form.display_name, 64).ok_or(Error::BadName)?;
        let email = form.email.as_deref().map(clean_email).transpose()?;
        let (now, user, signup) = (self.now(), Ulid::new(), Ulid::new());
        in_tx(store, |c| {
            if !signups_open(c)? {
                return Err(Error::SignupsClosed);
            }
            reclaim(c, hook, now)?;
            let taken = c.opt::<(Ulid,)>(
                "SELECT user_id FROM member_profiles WHERE handle = ?1 OR skeleton = ?2",
                (&handle, &skeleton),
            )?;
            if taken.is_some() {
                return Err(Error::HandleTaken);
            }
            c.execute(
                "INSERT INTO users (id, display_name, role) VALUES (?1, ?2, ?3)",
                (user, name, MEMBER),
            )?;
            c.execute(
                "INSERT INTO member_profiles (user_id, handle, skeleton, email, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                (user, &handle, &skeleton, &email, now),
            )?;
            c.execute(
                "INSERT INTO member_signups (id, user_id, created_ms) VALUES (?1, ?2, ?3)",
                (signup, user, now),
            )?;
            Ok(hook.record(c, &Event::SignupStarted { user, signup })?)
        })?;
        let (challenge, ccr) = self.passkeys.start_registration(store, user)?;
        store.write(|c| {
            c.execute(
                "UPDATE member_signups SET challenge_id = ?2 WHERE id = ?1",
                (signup, challenge),
            )
        })?;
        Ok((challenge, ccr))
    }

    /// Finish a sign-up: re-checks the switch, stores the passkey, activates the
    /// profile. Returns `(user, passkey)`; sign the member in through A2-03 next.
    pub fn finish_signup(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        challenge: Ulid,
        resp: &RegisterPublicKeyCredential,
        label: &str,
    ) -> Result<(Ulid, Ulid)> {
        if !store.read(|c| Ok(signups_open(c)))?? {
            return Err(Error::SignupsClosed);
        }
        let (signup, user) = store.read(|c| {
            let row: Option<(Ulid, Ulid)> = c.opt(
                "SELECT s.id, s.user_id FROM member_signups s
                 JOIN member_profiles p ON p.user_id = s.user_id
                 WHERE s.challenge_id = ?1 AND s.done_ms IS NULL AND p.status = 'pending'",
                [challenge],
            )?;
            Ok(row.ok_or(Error::NotYourCeremony))
        })??;
        let passkey = self
            .passkeys
            .finish_registration(store, challenge, resp, label)?;
        let now = self.now();
        let out = in_tx(store, |c| {
            c.execute(
                "UPDATE member_signups SET done_ms = ?2 WHERE id = ?1",
                (signup, now),
            )?;
            let n = c.execute(
                "UPDATE member_profiles SET status = 'active'
                 WHERE user_id = ?1 AND status = 'pending'",
                [user],
            )?;
            if n != 1 {
                return Err(Error::NotYourCeremony);
            }
            Ok(hook.record(c, &Event::SignupCompleted { user, passkey })?)
        });
        if let Err(e) = out {
            store.write(|c| {
                c.execute(
                    "UPDATE passkeys SET revoked_at = strftime('%Y-%m-%dT%H:%M:%fZ','now')
                     WHERE id = ?1",
                    [passkey],
                )
            })?;
            return Err(e);
        }
        Ok((user, passkey))
    }
}
