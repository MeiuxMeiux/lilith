//! SEC-A5: the compare-and-set half of a sign-in. The credential row as read carries the
//! signature counter; the write only lands if that row is unchanged, so two parallel
//! assertions verified against one counter cannot both win.

use lilith_store::{Store, Ulid};

use super::{in_tx, Error, Result, SignIn};

/// A verified assertion waiting for its compare-and-set counter write.
pub(crate) struct Verified {
    pub(super) user: Ulid,
    pub(super) passkey: Ulid,
    pub(super) changed: bool,
    pub(super) old: String,
    pub(super) new: String,
}

/// The write half: CAS on the credential as read; zero rows means someone else won.
pub(super) fn commit_sign_in(store: &Store, v: Verified) -> Result<SignIn> {
    let Verified {
        user,
        passkey,
        changed,
        old: cred,
        new,
    } = v;
    in_tx(store, |c| {
        let n = c.execute(
            "UPDATE passkeys SET last_used_at = strftime('%Y-%m-%dT%H:%M:%fZ','now'),
             credential = CASE WHEN ?2 THEN ?3 ELSE credential END
             WHERE id = ?1 AND revoked_at IS NULL AND credential = ?4",
            (passkey, changed, new, &cred),
        )?;
        if n == 1 {
            return Ok(SignIn { user, passkey });
        }
        let live: Option<(i64,)> = c.opt(
            "SELECT 1 FROM passkeys WHERE id = ?1 AND revoked_at IS NULL",
            [passkey],
        )?;
        Err(match live {
            Some(_) => Error::CounterRace(passkey),
            None => Error::UnknownCredential,
        })
    })
}
