//! Desk errors: every refusal is typed and maps to one HTTP status.

use axum::http::StatusCode;

use crate::checklist::Check;
use crate::model::{Action, State};

/// Desk result alias.
pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("desk store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("story {0} not found")]
    NotFound(String),
    #[error("missing permission {0}")]
    Forbidden(&'static str),
    #[error("cannot {action} a story that is {from}")]
    Illegal { from: State, action: Action },
    #[error("locked by {holder} until {expires_at}")]
    Locked { holder: String, expires_at: i64 },
    #[error("publish checklist failed: {}", names(.0))]
    Checklist(Vec<Check>),
    #[error("bad input: {0}")]
    Bad(String),
    #[error("audit refused: {0}")]
    Audit(String),
    #[error("content: {0}")]
    Content(String),
    #[error("draft link is unknown, revoked or expired")]
    DeadLink,
}

fn names(c: &[Check]) -> String {
    let v: Vec<&str> = c.iter().map(|c| c.id).collect();
    v.join(", ")
}

impl Error {
    /// The HTTP status this refusal answers with.
    pub fn status(&self) -> StatusCode {
        match self {
            Error::NotFound(_) | Error::DeadLink => StatusCode::NOT_FOUND,
            Error::Forbidden(_) => StatusCode::FORBIDDEN,
            Error::Illegal { .. } | Error::Locked { .. } => StatusCode::CONFLICT,
            Error::Checklist(_) | Error::Bad(_) => StatusCode::UNPROCESSABLE_ENTITY,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }
}
