//! Types, limits and the error every household call returns.

use std::sync::Arc;

/// Milliseconds since the Unix epoch, injected so tests can move time.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

pub const MAX_NAME: usize = 80;
pub const MAX_RELATION: usize = 40;
pub const MAX_PHONE: usize = 32;
pub const MAX_NOTES: usize = 4000;
pub const MAX_PHOTO: usize = 8 * 1024 * 1024;
pub const REASON_MIN: usize = 8;
pub const MAX_REASON: usize = 300;
/// The dietary tags a list may show (detail goes in the sealed notes).
pub const DIETARY: &[&str] = &[
    "vegetarian",
    "vegan",
    "halal",
    "kosher",
    "gluten-free",
    "dairy-free",
    "nut-free",
];

/// Why a household call refused; [`Error::word`] is the wire error code.
#[derive(Debug)]
pub enum Error {
    /// Missing, too long or malformed input (field named for logs only).
    Invalid(&'static str),
    /// Not this guardian's row (or no such row for them).
    NotGuardian,
    Unknown,
    ConsentRequired,
    TooLarge,
    BadType,
    /// A sealed read without a reason.
    Reason,
    /// Too many failed pickup-code tries.
    Limited,
    Seal(String),
    Objects(String),
    Store(lilith_store::Error),
}

impl Error {
    pub fn word(&self) -> &'static str {
        match self {
            Error::Invalid(_) => "invalid",
            Error::NotGuardian => "not_guardian",
            Error::Unknown => "unknown",
            Error::ConsentRequired => "consent_required",
            Error::TooLarge => "too_large",
            Error::BadType => "bad_type",
            Error::Reason => "reason_required",
            Error::Limited => "rate_limited",
            Error::Seal(_) => "sealed",
            Error::Objects(_) | Error::Store(_) => "store",
        }
    }
}

impl From<lilith_store::Error> for Error {
    fn from(e: lilith_store::Error) -> Self {
        Error::Store(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// A required trimmed text field of at most `max` chars.
pub(crate) fn text(v: &str, max: usize, field: &'static str) -> Result<String> {
    let t = v.trim();
    if t.is_empty() || t.chars().count() > max || t.chars().any(char::is_control) {
        return Err(Error::Invalid(field));
    }
    Ok(t.to_string())
}

/// A loose phone check (same rule as the portal): + ( ) - spaces and 7..20 digits.
pub(crate) fn phone(v: &str) -> Result<String> {
    let p = text(v, MAX_PHONE, "phone")?;
    let digits = p.chars().filter(char::is_ascii_digit).count();
    let shape = p.chars().all(|c| c.is_ascii_digit() || " +()-".contains(c));
    if !shape || !(7..=20).contains(&digits) {
        return Err(Error::Invalid("phone"));
    }
    Ok(p)
}

/// One kid as a list may show it: flags only, never sealed detail.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Kid {
    pub id: String,
    pub display_name: String,
    pub birth_year: i64,
    pub has_allergy: bool,
    pub dietary: Vec<String>,
    pub has_notes: bool,
    pub has_photo: bool,
    pub photo_consent_by: Option<String>,
    pub photo_consent_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub phone: String,
    pub relation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Pickup {
    pub id: String,
    pub name: String,
    pub relation: String,
    pub has_photo: bool,
    pub active: bool,
}
