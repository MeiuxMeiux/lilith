//! Guest voting gates. A guest is a first-party random id (`g` + ULID) the host keeps
//! in its own `__Host-` cookie (no third-party cookie, no fingerprinting). Each guest
//! ballot passes, in order: an empty honeypot field, a well-formed guest id, the rate
//! limit (per client key from K1-09 and per guest id) and the K1-09 proof of work.

use std::str::FromStr;

use lilith_store::Ulid;

use super::Polls;
use crate::comments::{Error, Result};

/// One guest ballot's proof material, as the host's form handler received it.
#[derive(Debug, Clone, Default)]
pub struct GuestBallot {
    /// The first-party guest id from [`Polls::guest_id`].
    pub guest_id: String,
    /// The K1-09 client key (salted IP hash, hex) the host rate-limits by.
    pub client: String,
    /// The PoW challenge the page was served with, and the client's counter.
    pub challenge: String,
    pub solution: String,
    /// The hidden form field; anything in it means a bot.
    pub honeypot: String,
}

/// `g` followed by a valid ULID.
pub(super) fn id_ok(id: &str) -> bool {
    id.strip_prefix('g')
        .is_some_and(|u| u.len() == 26 && Ulid::from_str(u).is_ok())
}

impl Polls {
    /// A fresh guest id for the host to set in a first-party cookie.
    pub fn guest_id() -> String {
        format!("g{}", Ulid::new())
    }

    /// Every guest gate; `Ok` means the ballot may be stored.
    pub(super) fn admit_guest(&self, g: &GuestBallot) -> Result<()> {
        if !g.honeypot.is_empty() {
            return Err(Error::Bot);
        }
        if !id_ok(&g.guest_id) || g.client.is_empty() {
            return Err(Error::Bad("bad guest id"));
        }
        let by_client = self.guests.admit(&format!("c:{}", g.client));
        let by_id = self.guests.admit(&format!("g:{}", g.guest_id));
        if !(by_client && by_id) {
            return Err(Error::RateLimited);
        }
        if g.challenge.is_empty() || !(self.pow)(&g.challenge, &g.solution) {
            return Err(Error::Bot);
        }
        Ok(())
    }
}
