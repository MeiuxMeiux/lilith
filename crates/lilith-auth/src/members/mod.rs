//! Member accounts: optional public sign-up (card A2-09).
//!
//! - Sign-up is off by default. The switch lives in `member_settings` and is read live
//!   on every start and finish; flipping it needs `settings.edit` ([`Members::set_signups`]).
//! - [`Members::start_signup`] checks the handle ([`handle::parse`]: NFKC, lowercase,
//!   3-30 `[a-z0-9_-]`, no edge dash, not [`RESERVED`], confusable skeleton unique),
//!   creates a `member` user and starts an A2-02 passkey registration;
//!   [`Members::finish_signup`] stores the passkey and activates the profile. A pending
//!   sign-up whose ceremony never finished frees its handle after [`PENDING_MS`].
//! - Members only ever get the `member` role, so RBAC (live) refuses every admin check.
//! - Profile: display name, plain-text bio, avatar *key reference* only. Devices are
//!   self-service through A2-03 [`Devices`](crate::devices::Devices) (actor == user).
//! - Deletion is soft first ([`Members::delete`]: status `deleted`, `users.deleted_at`,
//!   every session revoked) and returns a [`ScrubJob`] for the K1-04 queue. The scrub
//!   ([`Members::scrub`]) UPDATEs email, handle, bio, avatar and passkeys away and
//!   renames the user [`DELETED_NAME`]; it never DELETEs, and is idempotent.
//! - Every change emits an [`Event`] through [`AuditHook`] on the same connection.
//!   No event holds an email, handle or bio.

mod delete;
mod error;
mod gate;
pub mod handle;
mod profile;
mod schema;
mod signup;
#[cfg(test)]
mod tests_delete;
#[cfg(test)]
mod tests_handle;
#[cfg(test)]
mod tests_rbac;
#[cfg(test)]
mod tests_rig;
#[cfg(test)]
mod tests_signup;
#[cfg(test)]
mod tests_sweep;

use std::sync::Arc;

use lilith_store::{Conn, Store, Ulid};

use crate::webauthn::{Clock, Passkeys};

pub use delete::ScrubJob;
pub use error::{Error, Result};
pub use gate::signups_open;
pub use handle::RESERVED;
pub use profile::{attribution, Profile, ProfileEdit};
pub use schema::{migrations, PLUGIN};
pub use signup::SignUp;

/// The only role a public sign-up ever gets.
pub const MEMBER: &str = "member";
/// What content shows for a deleted member.
pub const DELETED_NAME: &str = "deleted user";
/// K1-04 job kind of the scrub; the payload is the user id.
pub const SCRUB_JOB: &str = "auth.member.scrub";
/// A sign-up whose passkey ceremony has not finished frees its handle after 30 minutes.
pub const PENDING_MS: i64 = 30 * 60 * 1000;
/// Permission needed to open or close sign-ups.
pub const SETTINGS: &str = "settings.edit";

/// One member change, as handed to the audit appender (K1-07). No PII.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    SignupsSet {
        actor: Ulid,
        open: bool,
    },
    SignupStarted {
        user: Ulid,
        signup: Ulid,
    },
    SignupCompleted {
        user: Ulid,
        passkey: Ulid,
    },
    Abandoned {
        user: Ulid,
    },
    ProfileEdited {
        actor: Ulid,
        user: Ulid,
    },
    Deleted {
        actor: Ulid,
        user: Ulid,
        sessions: usize,
    },
    Scrubbed {
        user: Ulid,
        passkeys: usize,
    },
}

/// Receives every change; writes on `c`, inside the change's transaction.
pub trait AuditHook {
    fn record(&self, c: &Conn<'_>, event: &Event) -> lilith_store::Result<()>;
}

/// The members service: one per site, cheap to clone.
#[derive(Debug, Clone)]
pub struct Members {
    passkeys: Passkeys,
    clock: Arc<dyn Clock>,
}

impl Members {
    pub fn new(passkeys: Passkeys, clock: Arc<dyn Clock>) -> Self {
        Self { passkeys, clock }
    }

    fn now(&self) -> i64 {
        self.clock.now_ms()
    }
}

/// Run `f` in a write transaction; any error (refusal or store) rolls everything back.
pub(crate) fn in_tx<T>(store: &Store, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
    let mut refused = None;
    let out = store.write(|c| match f(c) {
        Ok(v) => Ok(v),
        Err(Error::Store(e)) => Err(e),
        Err(e) => {
            refused = Some(e);
            Err(lilith_store::Error::Refused("member refusal".into()))
        }
    });
    match (out, refused) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(e.into()),
    }
}

/// Trimmed text of 1..=`max` characters with no control characters.
fn clean_line(s: &str, max: usize) -> Option<&str> {
    let t = s.trim();
    let n = t.chars().count();
    (n > 0 && n <= max && !t.chars().any(char::is_control)).then_some(t)
}
