//! Adding a passkey with a recovery code (W3-02b1). Never returns a session.
//!
//! Start reserves the code for one challenge TTL (the challenge's `bound_to`), so a
//! second start while reserved is refused ([`crate::webauthn::Error::Reserved`]); only a
//! successful finish spends it. A failed finish burns the challenge and frees the code
//! at once; an abandoned one frees it when the challenge expires. The new passkey's
//! `established_by` is `recovery:<set id>`.

use lilith_store::{Store, Ulid};

use crate::rbac;
use crate::setup::ceremony::in_tx;
use crate::setup::kdf::{self, COST, SELECTOR};
use crate::setup::{AuditHook, Error, Event, Result, Setup};
use crate::webauthn::{CreationChallengeResponse, Origin, RegisterPublicKeyCredential};

const BOUND: &str = "recovery-code:";

impl Setup {
    /// Check a recovery code (not spent) and start registering a passkey for its user.
    /// Returns the challenge id and options; no session.
    pub fn recovery_add_start(
        &self,
        store: &Store,
        input: &str,
    ) -> Result<(Ulid, CreationChallengeResponse)> {
        let (code, user, set) = check(store, input)?;
        store.read(|c| Ok(rbac::role_of(c, user)))??;
        let by = format!("recovery:{set}");
        let bound = format!("{BOUND}{code}");
        let o = Origin {
            by: Some(&by),
            bound: Some(&bound),
        };
        Ok(self.passkeys.start_bound(store, user, o)?)
    }

    /// Finish a [`Setup::recovery_add_start`] ceremony: store the passkey, then spend the
    /// code and audit ([`Event::RecoveryUsed`]) in one transaction. Returns `(user,
    /// passkey)`, never a session. If the spend or audit fails the passkey is revoked.
    pub fn recovery_add_finish(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        challenge: Ulid,
        resp: &RegisterPublicKeyCredential,
        label: &str,
    ) -> Result<(Ulid, Ulid)> {
        let row: Option<(String, Ulid)> = store.read(|c| {
            c.opt(
                "SELECT bound_to, user_id FROM webauthn_challenges
                 WHERE id = ?1 AND kind = 'register' AND bound_to IS NOT NULL",
                [challenge],
            )
        })?;
        let (bound, user) = row.ok_or(Error::NotYourCeremony)?;
        let code: Ulid = bound
            .strip_prefix(BOUND)
            .and_then(|s| s.parse().ok())
            .ok_or(Error::NotYourCeremony)?;
        let passkey = self
            .passkeys
            .finish_registration(store, challenge, resp, label)?;
        let now = self.now();
        let out = in_tx(store, |c| {
            rbac::role_of(c, user)?;
            let n = c.execute(
                "UPDATE recovery_codes SET used_ms = ?2
                 WHERE id = ?1 AND user_id = ?3 AND used_ms IS NULL",
                (code, now, user),
            )?;
            if n != 1 {
                return Err(Error::BadCode);
            }
            Ok(hook.record(c, &Event::RecoveryUsed { user, code })?)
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

/// Verify an unused code without spending it: `(code id, user, set id)`. A miss costs
/// the same derivation as a wrong code; all failures are [`Error::BadCode`].
pub(super) fn check(store: &Store, input: &str) -> Result<(Ulid, Ulid, Ulid)> {
    let code = kdf::normalize(input).ok_or(Error::BadCode)?;
    type Head = (Ulid, Ulid, Ulid, Vec<u8>);
    type Cost = (Vec<u8>, u32, u32);
    let row: Option<(Head, Cost)> = store.read(|c| {
        let head: Option<Head> = c.opt(
            "SELECT id, user_id, set_id, salt FROM recovery_codes
             WHERE selector = ?1 AND used_ms IS NULL",
            [&code[..SELECTOR]],
        )?;
        let Some(head) = head else { return Ok(None) };
        let sql = "SELECT hash, kdf_m, kdf_t FROM recovery_codes WHERE id = ?1";
        Ok(Some((head.clone(), c.one(sql, [head.0])?)))
    })?;
    // Derive even when no row matched, so a miss costs the same as a wrong code.
    let ((id, user, set, salt), (want, m, t)) = row.unwrap_or_else(|| {
        let z = Ulid::new();
        ((z, z, z, vec![0; 16]), (vec![], COST.0, COST.1))
    });
    let got = kdf::hash(&code, &salt, m, t)?;
    if want.is_empty() || !kdf::same(&got, &want) {
        return Err(Error::BadCode);
    }
    Ok((id, user, set))
}
