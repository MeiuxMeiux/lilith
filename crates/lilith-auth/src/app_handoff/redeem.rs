//! Step 3: the app trades code + verifier for a session. The code is burned first.

use lilith_store::{Conn, Store, Ulid};
use subtle::ConstantTimeEq;

use super::start::{code_hash, s256, well_formed};
use super::{in_tx, AppHandoff, AuditHook, Error, Event, Result};
use crate::devices::{self, live_owner};
use crate::session::{self, Issued};
use crate::webauthn::SignIn;

/// An approved handoff whose code was just burned.
struct Burned {
    id: Ulid,
    who: SignIn,
    challenge: String,
    expires_ms: i64,
}

/// Burn the unused row for `code` (one use, good or not).
fn burn(c: &Conn<'_>, code: &str, now: i64) -> Result<Option<Burned>> {
    let q = "SELECT id, user_id, passkey_id FROM app_handoffs
             WHERE code_hash = ?1 AND used_ms IS NULL";
    let Some((id, user, passkey)) = c.opt::<(Ulid, Ulid, Ulid)>(q, [code_hash(code)])? else {
        return Ok(None);
    };
    let q = "SELECT challenge, code_expires_ms FROM app_handoffs WHERE id = ?1";
    let (challenge, expires_ms) = c.one::<(String, i64)>(q, [id])?;
    c.execute(
        "UPDATE app_handoffs SET used_ms = ?2 WHERE id = ?1",
        (id, now),
    )?;
    Ok(Some(Burned {
        id,
        who: SignIn { user, passkey },
        challenge,
        expires_ms,
    }))
}

/// Why a burned code may not sign in, if anything.
fn refusal(c: &Conn<'_>, b: &Burned, verifier: &str, now: i64) -> Result<Option<&'static str>> {
    let sent = s256(verifier);
    if !bool::from(sent.as_bytes().ct_eq(b.challenge.as_bytes())) {
        return Ok(Some("wrong verifier"));
    }
    if now >= b.expires_ms {
        return Ok(Some("expired"));
    }
    if live_owner(c, b.who.passkey)? != Some(b.who.user) {
        return Ok(Some("passkey removed"));
    }
    Ok(None)
}

impl AppHandoff {
    /// Redeem `code` with the `verifier` behind the challenge the handoff started with.
    /// `previous` is any session token sent along; it is revoked, as with a passkey sign-in.
    /// Every refusal is [`Error::Invalid`] and leaves the code burned.
    pub fn redeem(
        &self,
        store: &Store,
        hook: &dyn AuditHook,
        code: &str,
        verifier: &str,
        previous: Option<&str>,
    ) -> Result<Issued> {
        if !well_formed(code) {
            return Err(Error::Invalid);
        }
        let now = self.now();
        let out = in_tx(store, |c| {
            let Some(b) = burn(c, code, now)? else {
                return Ok(None);
            };
            let (handoff, user) = (b.id, b.who.user);
            if let Some(why) = refusal(c, &b, verifier, now)? {
                let ev = Event::Refused { handoff, user, why };
                hook.record(c, &ev)?;
                return Ok(None); // commits the burn
            }
            let issued = self.devices.sign_in_on(c, b.who, "app", previous);
            let issued = issued.map_err(|e| match e {
                devices::Error::Store(e) | devices::Error::Session(session::Error::Store(e)) => {
                    Error::Store(e)
                }
                _ => Error::Invalid, // the user was removed
            })?;
            let session = issued.id;
            let ev = Event::Redeemed {
                handoff,
                user,
                session,
            };
            hook.record(c, &ev)?;
            Ok(Some(issued))
        });
        out?.ok_or(Error::Invalid)
    }
}
