//! One error type for the engine.

/// What went wrong; `Invalid` and `Duplicate` are the caller's, the rest the host's.
#[derive(Debug)]
pub enum Error {
    Store(lilith_store::Error),
    Invalid(String),
    Duplicate,
    NotFound,
    Seal(String),
}

pub type Result<T> = std::result::Result<T, Error>;

impl From<lilith_store::Error> for Error {
    fn from(e: lilith_store::Error) -> Self {
        match e {
            lilith_store::Error::NotFound => Error::NotFound,
            e => Error::Store(e),
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Store(e) => write!(f, "store: {e}"),
            Error::Invalid(why) => write!(f, "invalid: {why}"),
            Error::Duplicate => f.write_str("duplicate"),
            Error::NotFound => f.write_str("not found"),
            Error::Seal(why) => write!(f, "seal: {why}"),
        }
    }
}

impl std::error::Error for Error {}

pub(crate) fn invalid<T>(why: &str) -> Result<T> {
    Err(Error::Invalid(why.to_owned()))
}
