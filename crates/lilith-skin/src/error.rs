//! Typed reasons a skin is refused; a refused skin falls back to the default.

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SkinError {
    #[error("io: {0}")]
    Io(String),
    #[error("bad skin.toml: {0}")]
    BadManifest(String),
    #[error("font '{0}' is not in the vendored font catalog")]
    UnknownFont(String),
    #[error("tokens.css missing token {0}")]
    MissingToken(String),
    #[error("token {0} must be #rrggbb")]
    BadColor(String),
    #[error("symlink in pack: {0}")]
    Symlink(String),
    #[error("unsafe path in pack: {0}")]
    UnsafePath(String),
    #[error("pack too large: {0}")]
    TooLarge(String),
    #[error("template {name}: {msg}")]
    Template { name: String, msg: String },
}

/// Why the engine kept (or fell back to) the default skin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fallback {
    pub skin: String,
    pub reason: SkinError,
}
