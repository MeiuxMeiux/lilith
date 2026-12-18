//! Typed ticket errors; nothing panics and nothing is truncated.

use crate::model::Status;

/// Every refusal names what was wrong.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("tickets store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("{field} is empty")]
    Empty { field: &'static str },
    #[error("{field} is {got} characters; the cap is {max}")]
    TooLong {
        field: &'static str,
        got: usize,
        max: usize,
    },
    #[error("{field} contains a control character")]
    Control { field: &'static str },
    #[error("page_url refused: {0}")]
    BadUrl(&'static str),
    #[error("bad origin configured: {0}")]
    BadOrigin(&'static str),
    #[error("ticket {0} not found")]
    NoTicket(String),
    #[error("status {from:?} cannot move to {to:?}")]
    BadTransition { from: Status, to: Status },
    #[error("a ticket holds at most {max} attachments")]
    TooManyAttachments { max: usize },
    #[error("attachment type not allowed: {0} (PNG, JPEG or WebP only)")]
    BadType(&'static str),
    #[error("anchor refused: {0}")]
    BadAnchor(&'static str),
    #[error("attachment refused: {0}")]
    Media(#[from] lilith_media::MediaError),
}

impl Error {
    /// The snake_case code for `{error: <code>}` bodies (W7-05b contract).
    pub fn code(&self) -> &'static str {
        match self {
            Self::Store(_) => "store",
            Self::Empty { .. } => "empty",
            Self::TooLong { .. } => "too_long",
            Self::Control { .. } => "bad_text",
            Self::BadUrl(_) => "bad_url",
            Self::BadOrigin(_) => "bad_origin",
            Self::NoTicket(_) => "not_found",
            Self::BadTransition { .. } => "bad_transition",
            Self::TooManyAttachments { .. } => "too_many_shots",
            Self::BadType(_) => "bad_image",
            Self::BadAnchor(_) => "bad_anchor",
            Self::Media(lilith_media::MediaError::TooLarge { .. }) => "too_large",
            Self::Media(lilith_media::MediaError::OverQuota { .. }) => "over_quota",
            Self::Media(lilith_media::MediaError::TooManyPixels { .. }) => "too_big_pixels",
            Self::Media(lilith_media::MediaError::Storage(_)) => "store",
            Self::Media(_) => "bad_image",
        }
    }

    /// The field at fault, when there is one.
    pub fn field(&self) -> Option<&'static str> {
        match self {
            Self::Empty { field } | Self::TooLong { field, .. } | Self::Control { field } => {
                Some(field)
            }
            Self::BadUrl(_) => Some("page_url"),
            _ => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
