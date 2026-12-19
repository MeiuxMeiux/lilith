//! Plugin errors in plain words; none carries key material.

use lilith_sdk::caps::CapError;

use crate::key::KeyError;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Key(#[from] KeyError),
    #[error("unknown license key")]
    UnknownKey,
    #[error("unknown client")]
    UnknownClient,
    #[error("this license key was revoked")]
    Revoked,
    #[error("this license key has expired")]
    KeyExpired,
    #[error("every seat on this license is in use")]
    SeatsFull,
    #[error("licensing is not enabled yet (no signing key)")]
    NoSigner,
    #[error("invalid input: {0}")]
    Invalid(&'static str),
    #[error("signing key is unreadable")]
    BadSigner,
    #[error("no OS randomness")]
    Random,
    #[error(transparent)]
    Cap(#[from] CapError),
    #[error(transparent)]
    Store(#[from] lilith_store::Error),
}

impl From<getrandom::Error> for Error {
    fn from(_: getrandom::Error) -> Self {
        Self::Random
    }
}
