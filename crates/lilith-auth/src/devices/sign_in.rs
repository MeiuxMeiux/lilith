//! Sessions issued through devices, so each one remembers which passkey started it.

use lilith_store::{Conn, Store};

use super::ops::owner_of;
use super::{in_tx, Devices, Error, Result};
use crate::session::Issued;
use crate::webauthn::SignIn;

impl Devices {
    /// Start a session after `Passkeys::finish_sign_in`, recording which passkey
    /// started it (so removing the passkey kills it). Same arguments as `Sessions::sign_in`.
    /// SEC-A16: the session row and its `device_sessions` row commit in ONE transaction,
    /// so a failure leaves neither (no window where a passkey removal misses a session).
    pub fn sign_in(
        &self,
        store: &Store,
        who: SignIn,
        label: &str,
        previous: Option<&str>,
    ) -> Result<Issued> {
        in_tx(store, |c| self.sign_in_on(c, who, label, previous))
    }

    /// [`Devices::sign_in`] on the caller's open write transaction `c`.
    pub(crate) fn sign_in_on(
        &self,
        c: &Conn<'_>,
        who: SignIn,
        label: &str,
        previous: Option<&str>,
    ) -> Result<Issued> {
        if owner_of(c, who.passkey)? != who.user {
            return Err(Error::UnknownDevice(who.passkey));
        }
        let issued = self.sessions.sign_in_on(c, who, label, previous)?;
        c.execute(
            "INSERT INTO device_sessions (session_id, passkey_id, created_ms)
             VALUES (?1, ?2, ?3)",
            (issued.id, who.passkey, self.now()),
        )?;
        Ok(issued)
    }
}
