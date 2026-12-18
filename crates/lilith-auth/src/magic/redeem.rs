//! Redeem a link: burn it first, then sign in a still-live member (one use).

use lilith_store::{Conn, Store, Ulid};

use super::request::token_hash;
use super::{Error, Magic, Result};
use crate::session::Issued;
use crate::webauthn::SignIn;

/// Same shape as a session token: exactly 64 lowercase hex chars.
fn well_formed(token: &str) -> bool {
    token.len() == 64
        && token
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Burn the unused row for `token`; the user it may sign in, if still valid now.
fn burn(c: &Conn<'_>, token: &str, now: i64) -> lilith_store::Result<Option<(Ulid, Ulid)>> {
    let q = "SELECT id, user_id, expires_ms FROM magic_links
             WHERE token_hash = ?1 AND used_ms IS NULL";
    let Some((id, user, expires)) = c.opt::<(Ulid, Option<Ulid>, i64)>(q, [token_hash(token)])?
    else {
        return Ok(None);
    };
    let n = c.execute(
        "UPDATE magic_links SET used_ms = ?2 WHERE id = ?1 AND used_ms IS NULL",
        (id, now),
    )?;
    let Some(user) = user.filter(|_| n == 1 && now < expires) else {
        return Ok(None);
    };
    let live = "SELECT EXISTS (SELECT 1 FROM users u JOIN member_profiles p
                ON p.user_id = u.id WHERE u.id = ?1 AND u.deleted_at IS NULL
                AND u.role = 'member' AND p.status = 'active')";
    Ok(c.one::<(bool,)>(live, [user])?.0.then_some((id, user)))
}

impl Magic {
    /// Sign in with link `token`. `previous` is any session token sent with the request;
    /// it is revoked so a planted session never gains the member's rights. Every
    /// failure is [`Error::Invalid`]; a link is burned on first use, valid or not.
    pub fn redeem(
        &self,
        store: &Store,
        token: &str,
        label: &str,
        previous: Option<&str>,
    ) -> Result<Issued> {
        if !well_formed(token) {
            return Err(Error::Invalid);
        }
        let now = self.now();
        let mut failed = None;
        let out = store.write(|c| {
            let Some((link, user)) = burn(c, token, now)? else {
                return Ok(None);
            };
            // Sessions ignore the passkey id; the link id stands in so it is traceable.
            let who = SignIn {
                user,
                passkey: link,
            };
            match self.sessions.sign_in_on(c, who, label, previous) {
                Ok(i) => Ok(Some(i)),
                Err(crate::session::Error::Store(e)) => Err(e),
                Err(e) => {
                    failed = Some(e);
                    Err(lilith_store::Error::Refused("magic sign-in".into()))
                }
            }
        });
        if let Some(e) = failed {
            return Err(e.into());
        }
        out?.ok_or(Error::Invalid)
    }
}
