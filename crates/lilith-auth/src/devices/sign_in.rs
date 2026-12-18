//! Sessions issued through devices, so each one remembers which passkey started it.

use lilith_store::Store;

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
        let now = self.now();
        in_tx(store, |c| {
            if owner_of(c, who.passkey)? != who.user {
                return Err(Error::UnknownDevice(who.passkey));
            }
            let issued = self.sessions.sign_in_on(c, who, label, previous)?;
            c.execute(
                "INSERT INTO device_sessions (session_id, passkey_id, created_ms)
                 VALUES (?1, ?2, ?3)",
                (issued.id, who.passkey, now),
            )?;
            Ok(issued)
        })
    }
}
