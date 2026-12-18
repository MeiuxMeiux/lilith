//! Types: errors, a member with certs, a crew seat, and the cert check (pure).

use serde::Serialize;

/// Milliseconds since the epoch, injectable for tests.
pub type Clock = std::sync::Arc<dyn Fn() -> i64 + Send + Sync>;

#[derive(Debug)]
pub enum Error {
    Invalid(String),
    Unknown,
    /// The member cannot crew that run; the reason in plain words.
    NotAssignable(String),
    Store(lilith_store::Error),
}

impl Error {
    /// The word the admin panel maps to plain language.
    pub fn word(&self) -> &'static str {
        match self {
            Self::Invalid(_) => "invalid",
            Self::Unknown => "not_found",
            Self::NotAssignable(_) => "not_assignable",
            Self::Store(_) => "store",
        }
    }
}

impl From<lilith_store::Error> for Error {
    fn from(e: lilith_store::Error) -> Self {
        Self::Store(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cert {
    pub id: String,
    pub kind: String,
    /// `YYYY-MM-DD`; the cert is valid only on days before it.
    pub expires: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Member {
    pub id: String,
    pub user: Option<String>,
    pub name: String,
    /// `adult` | `junior`.
    pub tier: String,
    pub phone: String,
    /// Archived: kept with its history, never assignable or counted.
    pub archived: bool,
    pub certs: Vec<Cert>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Seat {
    pub member: String,
    pub role: String,
}

/// Is `day` a plain `YYYY-MM-DD`?
pub fn is_day(day: &str) -> bool {
    let b = day.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
}

/// Why `m` cannot crew on `day`, or None when fit: every cert held must run past the day
/// (one ending on or before it blocks), an archived member never is, and an adult must hold every `required` kind.
pub fn unfit(m: &Member, day: &str, required: &[String]) -> Option<String> {
    if m.archived {
        return Some(format!("{} is archived", m.name));
    }
    if let Some(c) = m.certs.iter().find(|c| c.expires.as_str() <= day) {
        return Some(format!(
            "{} {} ends {}, on or before the run day {day}",
            m.name, c.kind, c.expires
        ));
    }
    if m.tier == "adult" {
        if let Some(k) = required
            .iter()
            .find(|k| !m.certs.iter().any(|c| &c.kind == *k))
        {
            return Some(format!("{} has no {k} on file", m.name));
        }
    }
    None
}
