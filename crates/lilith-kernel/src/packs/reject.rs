//! Typed reasons a pack is refused (shown verbatim in the admin panel).

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Reject {
    #[error("not a readable zip: {0}")]
    Zip(String),
    #[error("unsafe path in pack: {0}")]
    Traversal(String),
    #[error("symlink in pack: {0}")]
    Symlink(String),
    #[error("duplicate entry: {0}")]
    Duplicate(String),
    #[error("file too large: {0}")]
    FileTooLarge(String),
    #[error("pack too large (total or archive size)")]
    TotalTooLarge,
    #[error("too many files in pack")]
    TooManyFiles,
    #[error("compression ratio too high (zip bomb?): {0}")]
    Ratio(String),
    #[error("script content in {path}: {why}")]
    Script { path: String, why: String },
    #[error("HTML event handler in {0}")]
    EventHandler(String),
    #[error("script URL in {0}")]
    ScriptUrl(String),
    #[error("unsafe SVG {path}: {why}")]
    Svg { path: String, why: String },
    #[error("unknown file type: {0}")]
    UnknownType(String),
    #[error("file outside files/: {0}")]
    Layout(String),
    #[error("bad pack.toml: {0}")]
    Manifest(String),
    #[error("bad signature: {0}")]
    Signature(String),
    #[error("pack is not signed by a trusted key")]
    Untrusted,
    #[error("skin refused by the skin loader: {0}")]
    Skin(String),
    #[error("not installed: {0}")]
    NotInstalled(String),
    #[error("io: {0}")]
    Io(String),
    #[error("store: {0}")]
    Store(String),
}

impl From<lilith_store::Error> for Reject {
    fn from(e: lilith_store::Error) -> Self {
        Reject::Store(e.to_string())
    }
}

impl From<std::io::Error> for Reject {
    fn from(e: std::io::Error) -> Self {
        Reject::Io(e.to_string())
    }
}
