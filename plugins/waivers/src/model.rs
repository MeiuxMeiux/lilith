//! Types, limits and the error every waivers call returns.

use std::sync::Arc;

/// Milliseconds since the Unix epoch, injected so tests can move time.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;
pub const DAY_MS: i64 = 86_400_000;

pub const MAX_BODY: usize = 64 * 1024;
pub const MAX_TITLE: usize = 160;
pub const MAX_NAME: usize = 120;
pub const MAX_FIELD: usize = 120;
pub const MAX_PATH: usize = 16 * 1024;
pub const MAX_DAYS: i64 = 3_660;

/// How long a signature on a version stays good.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expiry {
    /// This many days after signing.
    Days(i64),
    /// Until this instant (ms), e.g. the season's end.
    SeasonEnd(i64),
}

/// One published version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Version {
    pub doc: String,
    pub slug: String,
    pub title: String,
    pub n: i64,
    pub body_md: String,
    pub sha256: String,
    pub published_ms: i64,
    pub expiry: Expiry,
}

/// A signature request (the member is the signer; the dependent id is opaque).
#[derive(Debug, Clone)]
pub struct SignIn<'a> {
    pub slug: &'a str,
    pub n: i64,
    pub signer: &'a str,
    pub dependent: &'a str,
    pub typed_name: &'a str,
    /// Drawn signature as SVG move/line path data ([`crate::path`]); empty = typed only.
    pub sig_path: &'a str,
    /// Initials per key clause (`c<n>` as the clauses are numbered in [`crate::clauses`]).
    pub initials: &'a [(String, String)],
    pub ip: &'a str,
    pub ua: &'a str,
}

/// A stored signature, as `valid_for` and the routes see it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signed {
    pub id: String,
    pub n: i64,
    pub signed_ms: i64,
    pub expires_ms: i64,
    pub pdf_key: String,
    pub pdf_sha256: String,
}

/// What went wrong, as a short machine word for the routes.
#[derive(Debug)]
pub enum Error {
    Invalid(&'static str),
    Unknown,
    Exists,
    NotLatest,
    Expired,
    Revoked,
    Forbidden,
    Objects(String),
    Store(lilith_store::Error),
}

impl Error {
    pub fn word(&self) -> &'static str {
        match self {
            Self::Invalid(w) => w,
            Self::Unknown => "unknown",
            Self::Exists => "exists",
            Self::NotLatest => "not_latest",
            Self::Expired => "expired",
            Self::Revoked => "revoked",
            Self::Forbidden => "forbidden",
            Self::Objects(_) => "objects",
            Self::Store(_) => "store",
        }
    }
}

impl From<lilith_store::Error> for Error {
    fn from(e: lilith_store::Error) -> Self {
        Self::Store(e)
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Objects(e) => write!(f, "objects: {e}"),
            Self::Store(e) => write!(f, "store: {e}"),
            e => f.write_str(e.word()),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// Text within `max` bytes, trimmed, not empty, no control characters.
pub fn text(s: &str, max: usize, word: &'static str) -> Result<String> {
    let t = s.trim();
    let bad = t.is_empty() || t.len() > max || t.chars().any(|c| c.is_control() && c != '\n');
    if bad {
        return Err(Error::Invalid(word));
    }
    Ok(t.to_string())
}

/// A slug or kind: 1..=64 of `a-z 0-9 - _ .`.
pub fn slug(s: &str) -> Result<&str> {
    let ok = (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"-_.".contains(&b));
    ok.then_some(s).ok_or(Error::Invalid("bad_slug"))
}
