//! Community errors; nothing panics. [`Error::status`] maps each to an HTTP status.

use axum::http::StatusCode;

/// Comment and moderation errors.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("community store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("node {0} not found")]
    NoNode(String),
    #[error("comment {0} not found")]
    NoComment(String),
    #[error("comments are off here")]
    Off,
    #[error("only signed-in members can comment")]
    NotMember,
    #[error("only the author can do that")]
    NotAuthor,
    #[error("bot check failed")]
    Bot,
    #[error("too many comments, try later")]
    RateLimited,
    #[error("the edit window has closed")]
    EditClosed,
    #[error("comment was deleted")]
    Deleted,
    #[error("bad request: {0}")]
    Bad(&'static str),
    #[error("you are banned from posting")]
    Banned,
    #[error("you have already flagged this")]
    Duplicate,
    #[error("moderator permission required")]
    Forbidden,
    #[error("moderation is not wired")]
    NoModeration,
    #[error("audit append failed: {0}")]
    Audit(String),
}

impl Error {
    /// The HTTP status a host route answers with.
    pub fn status(&self) -> StatusCode {
        match self {
            Self::NoNode(_) | Self::NoComment(_) | Self::Off => StatusCode::NOT_FOUND,
            Self::NotMember => StatusCode::UNAUTHORIZED,
            Self::NotAuthor | Self::Forbidden | Self::Banned | Self::Bot => StatusCode::FORBIDDEN,
            Self::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            Self::Duplicate | Self::EditClosed | Self::Deleted => StatusCode::CONFLICT,
            Self::Bad(_) => StatusCode::BAD_REQUEST,
            Self::Store(_) | Self::NoModeration | Self::Audit(_) => {
                StatusCode::INTERNAL_SERVER_ERROR
            }
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
