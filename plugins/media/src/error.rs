//! Typed media plugin failures, each with a stable code for the API.

/// Every refusal happens before anything is written.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Media(#[from] lilith_media::MediaError),
    #[error("store: {0}")]
    Store(#[from] lilith_store::Error),
    #[error("storage: {0}")]
    Storage(#[from] lilith_storage::StorageError),
    #[error("upload is {got} bytes; the cap for this kind is {cap}")]
    TooLarge { got: usize, cap: usize },
    #[error("unknown or unsupported content type (typed by content)")]
    Unknown,
    #[error("svg refused: {0}")]
    Svg(&'static str),
    #[error("refused: {0}")]
    Refused(&'static str),
    #[error("not found")]
    NotFound,
    #[error("in use by published owners: {0:?}")]
    InUse(Vec<String>),
    #[error("worker: {0}")]
    Join(String),
}

impl Error {
    /// Stable short code for JSON replies.
    pub fn code(&self) -> &'static str {
        use lilith_media::MediaError as M;
        match self {
            Self::TooLarge { .. } | Self::Media(M::TooLarge { .. }) => "too_large",
            Self::Media(M::TooManyPixels { .. } | M::DecodeLimit(_)) => "too_big_pixels",
            Self::Unknown | Self::Media(M::Unknown | M::Empty) => "unknown_type",
            Self::Media(_) => "bad_image",
            Self::Svg(_) => "svg_refused",
            Self::Refused(_) => "refused",
            Self::NotFound => "not_found",
            Self::InUse(_) => "in_use",
            Self::Store(_) | Self::Storage(_) | Self::Join(_) => "internal",
        }
    }
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;
