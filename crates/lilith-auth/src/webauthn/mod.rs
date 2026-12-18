//! Passkey registration and sign-in (card A2-02), on `webauthn-rs`.
//!
//! - Passkeys only: discoverable (resident) credentials, user verification required,
//!   ES256 only (RS256 is never offered nor accepted). No password or OTP path exists.
//! - Challenges live server-side in `webauthn_challenges`, expire after [`CHALLENGE_TTL_MS`]
//!   and are consumed on first use, in their own committed transaction, before the
//!   response is checked: a failed attempt burns the challenge too.
//! - RP id, RP name and origin come from [`Config`]; time comes from an injectable [`Clock`].
//! - Sign-in identifies a live user and passkey ([`SignIn`]) and nothing more; sessions
//!   and cookies are A2-04. Callers gate *who* may register a passkey (setup link A2-05,
//!   step-up device add A2-03); this module only runs the ceremony.

mod challenge;
mod clock;
mod counter;
mod register;
mod schema;
mod sign_in;
#[cfg(any(test, feature = "testkit"))]
pub mod softkey;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_cap;
#[cfg(test)]
mod tests_counter;
#[cfg(test)]
mod tests_fail;
#[cfg(test)]
mod tests_rig;

use std::sync::Arc;

use lilith_store::{Conn, Store, Ulid};
use webauthn_rs::prelude::{Url, Webauthn, WebauthnBuilder, WebauthnError};

pub(crate) use challenge::Origin;
pub use clock::{Clock, ManualClock, SystemClock};
pub use schema::{migrations, PLUGIN};
pub use webauthn_rs::prelude::{
    CreationChallengeResponse, PublicKeyCredential, RegisterPublicKeyCredential,
    RequestChallengeResponse,
};

/// How long a challenge stays usable: 5 minutes.
pub const CHALLENGE_TTL_MS: i64 = 5 * 60 * 1000;

/// Most live (unconsumed, unexpired) sign-in challenges one issuer may hold (SEC-A7).
pub const MAX_OUTSTANDING: i64 = 16;

/// Relying-party settings, from the site config.
#[derive(Debug, Clone)]
pub struct Config {
    /// Effective domain the credentials are bound to (`nocturne.test`).
    pub rp_id: String,
    /// Name shown by the authenticator.
    pub rp_name: String,
    /// The one origin allowed to run ceremonies (`https://nocturne.test`).
    pub origin: Url,
}

/// A successful sign-in: who, and with which passkey. No session is issued here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SignIn {
    pub user: Ulid,
    pub passkey: Ulid,
}

/// Passkey errors. Every refusal is typed; `Rejected` carries the webauthn reason.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("bad relying-party config: {0}")]
    Config(String),
    #[error("unknown challenge")]
    UnknownChallenge,
    #[error("challenge already used")]
    ChallengeUsed,
    #[error("challenge expired")]
    ChallengeExpired,
    #[error("another live ceremony holds this reservation")]
    Reserved,
    #[error("too many outstanding challenges for this client")]
    TooManyChallenges,
    #[error("challenge is for a different ceremony")]
    WrongCeremony,
    #[error("unknown or removed user {0}")]
    UnknownUser(Ulid),
    #[error("unknown, revoked or mismatched credential")]
    UnknownCredential,
    #[error("signature counter did not advance on passkey {0}: possible cloned authenticator")]
    PossibleClone(Ulid),
    #[error("passkey {0} counter changed by a parallel sign-in; retry")]
    CounterRace(Ulid),
    #[error("user verification missing")]
    NotVerified,
    #[error("bad label: 1 to 64 characters")]
    BadLabel,
    #[error("rejected: {0}")]
    Rejected(#[from] WebauthnError),
    #[error("state encoding: {0}")]
    State(String),
}

/// Passkey result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// The passkey service: one per site, cheap to clone.
#[derive(Debug, Clone)]
pub struct Passkeys {
    wa: Webauthn,
    clock: Arc<dyn Clock>,
}

impl Passkeys {
    /// Build from config; fails if `rp_id` is not the origin's effective domain.
    pub fn new(cfg: &Config, clock: Arc<dyn Clock>) -> Result<Self> {
        let wa = WebauthnBuilder::new(&cfg.rp_id, &cfg.origin)
            .and_then(|b| {
                b.rp_name(&cfg.rp_name)
                    .timeout(std::time::Duration::from_millis(CHALLENGE_TTL_MS as u64))
                    .build()
            })
            .map_err(|e| Error::Config(e.to_string()))?;
        Ok(Self { wa, clock })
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
            Err(lilith_store::Error::Refused("passkey refusal".into()))
        }
    });
    match (out, refused) {
        (_, Some(e)) => Err(e),
        (Ok(v), None) => Ok(v),
        (Err(e), None) => Err(e.into()),
    }
}
