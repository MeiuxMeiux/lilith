//! Sign-in ceremony: discoverable credential, user verification required.

use lilith_store::{Store, Ulid};
use sha2::{Digest, Sha256};
use webauthn_rs::prelude::{
    DiscoverableAuthentication, Passkey, PublicKeyCredential, RequestChallengeResponse,
    WebauthnError,
};

use super::challenge::{self, Kind};
use super::counter::Verified;
use super::{in_tx, Error, Passkeys, Result, SignIn, MAX_OUTSTANDING};

impl Passkeys {
    /// Start a sign-in. No username: the authenticator offers its discoverable passkeys.
    /// `mediation` is left unset so the page may use a button or conditional UI.
    /// Uncapped: servers use [`Passkeys::start_sign_in_for`].
    pub fn start_sign_in(&self, store: &Store) -> Result<(Ulid, RequestChallengeResponse)> {
        self.start(store, None)
    }

    /// Start a sign-in on behalf of `issuer` (`ip:<addr>` or `user:<id>`): refused with
    /// [`Error::TooManyChallenges`] while it already holds [`MAX_OUTSTANDING`] live ones.
    pub fn start_sign_in_for(
        &self,
        store: &Store,
        issuer: &str,
    ) -> Result<(Ulid, RequestChallengeResponse)> {
        self.start(store, Some(issuer_hash(issuer)))
    }

    fn start(
        &self,
        store: &Store,
        issuer: Option<String>,
    ) -> Result<(Ulid, RequestChallengeResponse)> {
        let (mut rcr, state) = self.wa.start_discoverable_authentication()?;
        rcr.mediation = None;
        let state = challenge::to_json(&state)?;
        let now = self.now();
        let id = in_tx(store, |c| {
            if let Some(who) = &issuer {
                let sql = "SELECT COUNT(*) FROM webauthn_challenges WHERE issued_to = ?1
                           AND consumed_ms IS NULL AND expires_ms > ?2";
                if c.one::<(i64,)>(sql, (who, now))?.0 >= MAX_OUTSTANDING {
                    return Err(Error::TooManyChallenges);
                }
            }
            let id = challenge::issue(c, Kind::SignIn, None, &state, now, Default::default())?;
            c.execute(
                "UPDATE webauthn_challenges SET issued_to = ?2 WHERE id = ?1",
                (id, issuer.as_deref()),
            )?;
            Ok(id)
        })?;
        Ok((id, rcr))
    }

    /// Finish a sign-in. On success returns the user and passkey, updates the
    /// signature counter and `last_used_at`. Removed users and revoked passkeys fail.
    ///
    /// SEC-A5: the counter write is compare-and-set on the credential row as read (it
    /// carries the counter), so of two parallel assertions verified against one counter
    /// exactly one wins; the other gets [`Error::CounterRace`]. A counter that does not
    /// move forward is refused as [`Error::PossibleClone`] (WebAuthn L2 §7.2 step 21).
    pub fn finish_sign_in(
        &self,
        store: &Store,
        challenge: Ulid,
        resp: &PublicKeyCredential,
    ) -> Result<SignIn> {
        let v = self.verify_sign_in(store, challenge, resp)?;
        super::counter::commit_sign_in(store, v)
    }

    /// The read-and-verify half of [`Passkeys::finish_sign_in`]; nothing is written
    /// except the burnt challenge. Split out so tests can interleave two ceremonies.
    pub(super) fn verify_sign_in(
        &self,
        store: &Store,
        challenge: Ulid,
        resp: &PublicKeyCredential,
    ) -> Result<Verified> {
        let (_, state): (_, DiscoverableAuthentication) =
            challenge::take(store, challenge, Kind::SignIn, self.now())?;
        let (handle, cred_id) = self.wa.identify_discoverable_authentication(resp)?;
        type Row = (Ulid, Ulid, String, String);
        let row: Option<Row> = store.read(|c| {
            c.opt(
                "SELECT p.id, p.user_id, p.credential, h.handle FROM passkeys p
                 JOIN passkey_handles h ON h.user_id = p.user_id
                 JOIN users u ON u.id = p.user_id
                 WHERE p.credential_id = ?1 AND p.revoked_at IS NULL
                   AND u.deleted_at IS NULL",
                [cred_id],
            )
        })?;
        let (passkey, user, cred, stored_handle) = row.ok_or(Error::UnknownCredential)?;
        if stored_handle != handle.to_string() {
            return Err(Error::UnknownCredential);
        }
        let mut pk: Passkey =
            serde_json::from_str(&cred).map_err(|e| Error::State(e.to_string()))?;
        let res = match self
            .wa
            .finish_discoverable_authentication_v2(resp, state, &pk)
        {
            Err(WebauthnError::CredentialPossibleCompromise) => {
                return Err(Error::PossibleClone(passkey))
            }
            r => r?,
        };
        if !res.user_verified() {
            return Err(Error::NotVerified);
        }
        let changed = pk.update_credential(&res) == Some(true);
        let new = serde_json::to_string(&pk).map_err(|e| Error::State(e.to_string()))?;
        Ok(Verified {
            user,
            passkey,
            changed,
            old: cred,
            new,
        })
    }
}

/// Tagged SHA-256 of an issuer key, so no raw IP or id sits in the challenge row.
fn issuer_hash(issuer: &str) -> String {
    let mut h = Sha256::new();
    h.update(b"lilith-challenge-issuer\0");
    h.update(issuer.as_bytes());
    hex::encode(h.finalize())
}
