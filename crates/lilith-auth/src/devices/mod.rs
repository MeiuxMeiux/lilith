//! Device management (card A2-03): a device is one passkey.
//!
//! - List and label: the device's own user, or an actor holding `users.manage` (live);
//!   only an owner touches an owner's devices. Every label edit is audited.
//! - Add (same device, `start_add`/`finish_add`) and add links need a step-up made
//!   within 5 minutes ([`Error::StepUp`] maps to 401 with the step-up hint).
//! - Cross-device add: `create_link` returns a single-use token (QR or link), valid
//!   for [`LINK_TTL_MS`]; only its tagged hash is stored. Every passkey records
//!   `established_by`: the session that added it (for a link, the one that minted it). The new device redeems it
//!   (`redeem_link` reserves it for one challenge TTL) and finishes with `finish_link`,
//!   which alone spends it; a failed finish releases it.
//! - Remove needs step-up, refuses the user's last live passkey ([`Error::LastPasskey`])
//!   and revokes, in the same transaction, every session that passkey started.
//!   Sessions must be issued through [`Devices::sign_in`] so the link is recorded.
//! - Every change emits an [`Event`] through [`AuditHook`] on the same connection.

mod add;
mod error;
pub mod http;
mod link;
mod ops;
pub mod qr;
mod redeem;
mod schema;
mod sign_in;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_add;
#[cfg(test)]
mod tests_link;
#[cfg(test)]
mod tests_minter;
#[cfg(test)]
mod tests_rig;
#[cfg(test)]
mod tests_scope;

use std::sync::Arc;

use lilith_store::{Conn, Store, Ulid};

use crate::rbac;
use crate::session::{Session, Sessions};
use crate::webauthn::{Clock, Passkeys};

pub use error::{Error, Result};
pub use link::AddLink;
pub(crate) use ops::live_owner;
pub use ops::DeviceInfo;
pub use schema::{migrations, PLUGIN};

/// How long a cross-device add link stays redeemable: 10 minutes.
pub const LINK_TTL_MS: i64 = 10 * 60 * 1000;

/// One device change, as handed to the audit appender (K1-07). Never holds a token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Added {
        actor: Ulid,
        user: Ulid,
        device: Ulid,
        via_link: bool,
    },
    Labeled {
        actor: Ulid,
        device: Ulid,
        from: String,
        to: String,
    },
    Removed {
        actor: Ulid,
        user: Ulid,
        device: Ulid,
        sessions: usize,
    },
    LinkCreated {
        actor: Ulid,
        user: Ulid,
        link: Ulid,
        expires_ms: i64,
    },
}

/// Receives every device change; writes on `c`, inside the change's transaction.
pub trait AuditHook {
    fn record(&self, c: &Conn<'_>, event: &Event) -> lilith_store::Result<()>;
}

/// The device service: one per site, cheap to clone.
#[derive(Debug, Clone)]
pub struct Devices {
    passkeys: Passkeys,
    sessions: Sessions,
    clock: Arc<dyn Clock>,
}

impl Devices {
    pub fn new(passkeys: Passkeys, sessions: Sessions, clock: Arc<dyn Clock>) -> Self {
        Self {
            passkeys,
            sessions,
            clock,
        }
    }

    fn now(&self) -> i64 {
        self.clock.now_ms()
    }
}

/// `Ok` only if the session stepped up within the last 5 minutes.
fn need_step_up(s: &Session) -> Result<()> {
    if s.stepped_up() {
        Ok(())
    } else {
        Err(Error::StepUp)
    }
}

/// Refuse unless `actor` may manage `user`'s devices (checked live).
fn may_manage(c: &Conn<'_>, actor: Ulid, user: Ulid) -> Result<()> {
    if actor == user {
        rbac::role_of(c, actor)?;
        return Ok(());
    }
    rbac::authorize(c, actor, "users.manage")?;
    if rbac::role_of(c, user)? == rbac::OWNER && rbac::role_of(c, actor)? != rbac::OWNER {
        return Err(Error::Forbidden("only an owner manages an owner's devices"));
    }
    Ok(())
}

/// Run `f` in a write transaction; any error (refusal or store) rolls everything back.
pub(crate) fn in_tx<T>(store: &Store, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
    let mut refused = None;
    let out = store.write(|c| match f(c) {
        Ok(v) => Ok(v),
        Err(Error::Store(e)) => Err(e),
        Err(e) => {
            refused = Some(e);
            Err(lilith_store::Error::Refused("device refusal".into()))
        }
    });
    match (out, refused) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(e.into()),
    }
}
