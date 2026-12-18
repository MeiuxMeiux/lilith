//! Registration ceremony: a discoverable, user-verified ES256 passkey for a live user.

use lilith_store::{Conn, Store, Ulid};
use webauthn_rs::prelude::{
    COSEAlgorithm, CreationChallengeResponse, CredentialID, Passkey, PasskeyRegistration,
    RegisterPublicKeyCredential, Uuid,
};
use webauthn_rs_proto::ResidentKeyRequirement;

use super::challenge::{self, Kind, Origin};
use super::{in_tx, Error, Passkeys, Result};

/// The only credential algorithm offered and accepted.
const ALG: COSEAlgorithm = COSEAlgorithm::ES256;

impl Passkeys {
    /// Start registering a passkey for `user`. Returns the challenge id (keep it
    /// server-side or in a pre-session) and the options for `navigator.credentials.create`.
    /// The passkey records no `established_by`; prefer [`Passkeys::start_registration_by`].
    pub fn start_registration(
        &self,
        store: &Store,
        user: Ulid,
    ) -> Result<(Ulid, CreationChallengeResponse)> {
        self.start_bound(store, user, Origin::default())
    }

    /// Like [`Passkeys::start_registration`]; the finished passkey records `by` as its
    /// `established_by` (session id, setup token id or `recovery:<set id>`).
    pub fn start_registration_by(
        &self,
        store: &Store,
        user: Ulid,
        by: Option<&str>,
    ) -> Result<(Ulid, CreationChallengeResponse)> {
        self.start_bound(store, user, Origin { by, bound: None })
    }

    /// Start a registration whose challenge also reserves `o.bound` (refused with
    /// [`Error::Reserved`] while another live challenge holds it).
    pub(crate) fn start_bound(
        &self,
        store: &Store,
        user: Ulid,
        o: Origin<'_>,
    ) -> Result<(Ulid, CreationChallengeResponse)> {
        in_tx(store, |c| {
            let name = live_user(c, user)?;
            let handle = handle_for(c, user)?;
            let exclude: Vec<(Vec<u8>,)> = c.all(
                "SELECT credential_id FROM passkeys WHERE user_id = ?1 AND revoked_at IS NULL",
                [user],
            )?;
            let exclude = exclude
                .into_iter()
                .map(|(b,)| CredentialID::from(b))
                .collect();
            let (mut ccr, state) =
                self.wa
                    .start_passkey_registration(handle, &name, &name, Some(exclude))?;
            let opts = &mut ccr.public_key;
            opts.pub_key_cred_params.retain(|p| p.alg == ALG as i64);
            if let Some(sel) = opts.authenticator_selection.as_mut() {
                sel.require_resident_key = true;
                sel.resident_key = Some(ResidentKeyRequirement::Required);
            }
            let state = es256_only(challenge::to_json(&state)?)?;
            let id = challenge::issue(c, Kind::Register, Some(user), &state, self.now(), o)?;
            Ok((id, ccr))
        })
    }

    /// Finish registration with the browser's response; stores the passkey under `label`.
    /// The challenge is consumed first, so it cannot be retried on failure.
    pub fn finish_registration(
        &self,
        store: &Store,
        challenge: Ulid,
        resp: &RegisterPublicKeyCredential,
        label: &str,
    ) -> Result<Ulid> {
        let label = label.trim();
        if label.is_empty() || label.chars().count() > 64 {
            return Err(Error::BadLabel);
        }
        let (user, state): (_, PasskeyRegistration) =
            challenge::take(store, challenge, Kind::Register, self.now())?;
        let user = user.ok_or(Error::UnknownChallenge)?;
        let (by,): (Option<String>,) = store.read(|c| {
            c.one(
                "SELECT established_by FROM webauthn_challenges WHERE id = ?1",
                [challenge],
            )
        })?;
        let pk: Passkey = self.wa.finish_passkey_registration(resp, &state)?;
        let cred = serde_json::to_string(&pk).map_err(|e| Error::State(e.to_string()))?;
        in_tx(store, |c| {
            live_user(c, user)?;
            let id = Ulid::new();
            c.execute(
                "INSERT INTO passkeys (id, user_id, label, credential_id, credential,
                 established_by) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (id, user, label, pk.cred_id().as_slice(), cred, by),
            )?;
            Ok(id)
        })
    }
}

/// The user's display name, if the user exists and is not removed.
pub(super) fn live_user(c: &Conn<'_>, user: Ulid) -> Result<String> {
    c.opt::<(String,)>(
        "SELECT display_name FROM users WHERE id = ?1 AND deleted_at IS NULL",
        [user],
    )?
    .map(|(n,)| n)
    .ok_or(Error::UnknownUser(user))
}

/// The user's opaque WebAuthn user handle, created on first use (never the user id).
fn handle_for(c: &Conn<'_>, user: Ulid) -> Result<Uuid> {
    if let Some((h,)) = c.opt::<(String,)>(
        "SELECT handle FROM passkey_handles WHERE user_id = ?1",
        [user],
    )? {
        return Uuid::parse_str(&h).map_err(|e| Error::State(e.to_string()));
    }
    let h = Uuid::new_v4();
    c.execute(
        "INSERT INTO passkey_handles (user_id, handle) VALUES (?1, ?2)",
        (user, h.to_string()),
    )?;
    Ok(h)
}

/// Narrow the stored registration state to ES256, so webauthn-rs itself refuses any
/// other key type (`CredentialAlteredAlgFromRequest`). Fails closed if the shape moved.
fn es256_only(mut state: serde_json::Value) -> Result<serde_json::Value> {
    let algs = state
        .pointer_mut("/rs/credential_algorithms")
        .ok_or_else(|| Error::State("registration state has no algorithm list".into()))?;
    *algs = challenge::to_json(&[ALG])?;
    Ok(state)
}
