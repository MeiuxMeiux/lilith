//! First-boot setup, invites and recovery codes (card A2-05).
//!
//! - Setup: on an empty install [`Setup::mint_setup`] returns a single-use token (print
//!   once, never logged; [`SETUP_TTL_MS`], hash only, re-minting supersedes). Redeem burns
//!   it, creates the first owner and starts the passkey registration; finish stores it.
//!   Refused once another user exists or the owner has a live passkey ([`Error::OwnerExists`]);
//!   a failed ceremony leaves the owner passkey-less and a fresh link resumes that owner.
//! - Invites: minted by a live `users.invite` holder (re-checked at redeem) with a role
//!   (never more than the minter holds) and an expiry; single-use, hash only stored.
//!   Co-owner invites: `owner_invite.rs`; demoting another owner: `owner_removal.rs`.
//! - Recovery codes: [`RECOVERY_CODES`] per set, shown once, argon2id; operator rescue: `rescue.rs`.
//! - Every mint and use emits an [`Event`] on the same connection (never a token/code).

mod ceremony;
mod error;
mod first;
mod invite;
pub(crate) mod kdf;
mod owner_invite;
mod owner_removal;
mod recovery;
mod rescue;
mod schema;
#[cfg(test)]
mod tests_e2e;
#[cfg(test)]
mod tests_finish;
#[cfg(test)]
mod tests_first;
#[cfg(test)]
mod tests_invite;
#[cfg(test)]
mod tests_recovery;
#[cfg(test)]
mod tests_rescue;
#[cfg(test)]
mod tests_rig;
#[cfg(test)]
mod tests_stepup;
pub(crate) mod token;

use std::sync::Arc;

use lilith_store::{Conn, Ulid};

use crate::rbac;
use crate::webauthn::{Clock, Passkeys};

pub use error::{Error, Result};
pub use owner_invite::{OWNER_INVITES_PER_DAY, OWNER_INVITE_TTL_MS};
pub use owner_removal::{OwnerStep, Removal, OWNER_REMOVAL_DELAY_MS};
pub use recovery::RecoveryCodes;
pub use schema::{migrations, PLUGIN};
pub use token::Minted;

/// How long a setup link stays redeemable: 30 minutes.
pub const SETUP_TTL_MS: i64 = 30 * 60 * 1000;
/// Shortest and longest invite lifetime: 1 minute to 30 days.
pub const INVITE_TTL_MS: (i64, i64) = (60 * 1000, 30 * 24 * 60 * 60 * 1000);
/// Codes in one recovery set.
pub const RECOVERY_CODES: usize = 10;
/// Permission needed to mint an invite.
pub const INVITE: &str = "users.invite";

/// Which kind of single-use token an event is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Setup,
    Invite,
    /// An operator-minted owner recovery link (`setup_links`, `recovery = 1`).
    Recovery,
}

/// One setup, invite or recovery change, as handed to the audit appender (K1-07).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Minted {
        kind: Kind,
        actor: Option<Ulid>,
        id: Ulid,
        role: String,
        expires_ms: i64,
    },
    /// A token was burned; `user` is set when the use went on to a registration.
    Redeemed {
        kind: Kind,
        id: Ulid,
        user: Option<Ulid>,
        refused: Option<String>,
    },
    Completed {
        kind: Kind,
        id: Ulid,
        user: Ulid,
        passkey: Ulid,
    },
    RecoveryGenerated {
        user: Ulid,
        set: Ulid,
        count: usize,
        replaced: usize,
    },
    RecoveryUsed {
        user: Ulid,
        code: Ulid,
    },
    Rbac(rbac::Event),
    /// Co-owner steps: owner invite revoked or promoted, owner removal started/cancelled/done.
    OwnerStep(OwnerStep),
}

/// Receives every change; writes on `c`, inside the change's transaction.
pub trait AuditHook {
    fn record(&self, c: &Conn<'_>, event: &Event) -> lilith_store::Result<()>;
}

/// Forwards rbac events (first owner creation) into the setup hook.
struct RbacBridge<'a>(&'a dyn AuditHook);

impl rbac::AuditHook for RbacBridge<'_> {
    fn record(&self, c: &Conn<'_>, event: &rbac::Event) -> lilith_store::Result<()> {
        self.0.record(c, &Event::Rbac(event.clone()))
    }
}

/// The setup service: one per site, cheap to clone.
#[derive(Debug, Clone)]
pub struct Setup {
    passkeys: Passkeys,
    clock: Arc<dyn Clock>,
}

impl Setup {
    pub fn new(passkeys: Passkeys, clock: Arc<dyn Clock>) -> Self {
        Self { passkeys, clock }
    }

    fn now(&self) -> i64 {
        self.clock.now_ms()
    }
}

/// Trimmed display name: 1 to 128 characters, no control characters.
fn clean_name(name: &str) -> Result<&str> {
    let n = name.trim();
    if n.is_empty() || n.chars().count() > 128 || n.chars().any(char::is_control) {
        return Err(Error::BadName);
    }
    Ok(n)
}
