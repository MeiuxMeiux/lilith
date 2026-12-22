//! Handoff refusals and the transaction wrapper that keeps them typed.

use lilith_store::{Conn, Store};

/// Handoff errors. Approve and redeem failures are all [`Error::Invalid`] on purpose.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("random source failed: {0}")]
    Random(String),
    #[error("the challenge must be a PKCE S256 challenge (43 base64url characters)")]
    BadChallenge,
    #[error("too many sign-in tries; try later")]
    Limited,
    #[error("this sign-in is invalid, used or expired")]
    Invalid,
}

/// Handoff result alias.
pub type Result<T> = std::result::Result<T, Error>;

/// Run `f` in a write transaction; any error (refusal or store) rolls everything back.
pub(super) fn in_tx<T>(store: &Store, f: impl FnOnce(&Conn<'_>) -> Result<T>) -> Result<T> {
    let mut refused = None;
    let out = store.write(|c| {
        f(c).map_err(|e| match e {
            Error::Store(e) => e,
            e => {
                refused = Some(e);
                lilith_store::Error::Refused("app handoff refusal".into())
            }
        })
    });
    match refused {
        Some(e) => Err(e),
        None => Ok(out?),
    }
}
