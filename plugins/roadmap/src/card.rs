//! Card file parser (pure: bytes in, typed card or typed refusal out; no I/O).
//!
//! A card file is `<ID>.md`, at most [`MAX_BYTES`], UTF-8:
//! ```text
//! # NOC-12 Offline sync
//! Status: next
//! Visibility: public
//! Tags: sync, mobile
//! ```
//! The first `# ` line is `<ID> <title>`; the id must match the file name. Missing
//! `Visibility:` (or anything but `public`) means private. Missing `Status:` = later.

pub use crate::status::Status;

/// Largest card file read.
pub const MAX_BYTES: usize = 16 * 1024;
/// Longest title kept (characters); longer is refused, not cut.
pub const MAX_TITLE: usize = 200;
/// Most tags per card.
pub const MAX_TAGS: usize = 8;

/// One parsed card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub title: String,
    pub status: Status,
    /// True only for an explicit `Visibility: public`.
    pub public: bool,
    pub tags: Vec<String>,
}

/// Why a card file was refused.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("file name is not <ID>.md with a safe id")]
    BadName,
    #[error("file over {MAX_BYTES} bytes")]
    TooBig,
    #[error("not UTF-8")]
    NotUtf8,
    #[error("no `# <ID> <title>` heading")]
    NoHeading,
    #[error("heading id does not match the file name")]
    IdMismatch,
    #[error("title empty, over {MAX_TITLE} characters, or has control characters")]
    BadTitle,
    #[error("unknown status {0:?}")]
    BadStatus(String),
    #[error("bad tag {0:?}")]
    BadTag(String),
}

/// A safe card id: 1-32 ASCII letters, digits, `-` or `_`, not starting with `-`.
pub fn id_ok(id: &str) -> bool {
    (1..=32).contains(&id.len())
        && !id.starts_with('-')
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// The card id named by a file name (`NOC-12.md` -> `NOC-12`), if safe.
pub fn id_from_name(name: &str) -> Option<&str> {
    name.strip_suffix(".md").filter(|id| id_ok(id))
}

/// A tag key: 1-32 lowercase letters, digits, `-` or `_`.
pub fn tag_key(tag: &str) -> Option<String> {
    let t = tag.trim().to_ascii_lowercase();
    let ok = (1..=32).contains(&t.len())
        && t.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
    ok.then_some(t)
}

/// Parse one card file given its bare file name and bytes.
pub fn parse(name: &str, bytes: &[u8]) -> Result<Card, Refusal> {
    let id = id_from_name(name).ok_or(Refusal::BadName)?;
    if bytes.len() > MAX_BYTES {
        return Err(Refusal::TooBig);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| Refusal::NotUtf8)?;
    let head = text
        .lines()
        .find_map(|l| l.strip_prefix("# "))
        .ok_or(Refusal::NoHeading)?;
    let (hid, title) = head.trim().split_once(' ').ok_or(Refusal::NoHeading)?;
    if hid != id {
        return Err(Refusal::IdMismatch);
    }
    let title = title.trim();
    let n = title.chars().count();
    if n == 0 || n > MAX_TITLE || title.chars().any(char::is_control) {
        return Err(Refusal::BadTitle);
    }
    let field = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)).map(str::trim);
    let status = match field("Status:") {
        None => Status::Later,
        Some(s) => Status::parse(&s.to_ascii_lowercase())
            .ok_or_else(|| Refusal::BadStatus(s.chars().take(32).collect()))?,
    };
    let public = field("Visibility:").is_some_and(|v| v.eq_ignore_ascii_case("public"));
    let mut tags = Vec::new();
    for raw in field("Tags:")
        .unwrap_or("")
        .split(',')
        .filter(|t| !t.trim().is_empty())
    {
        let t = tag_key(raw).ok_or_else(|| Refusal::BadTag(raw.chars().take(32).collect()))?;
        if !tags.contains(&t) && tags.len() < MAX_TAGS {
            tags.push(t);
        }
    }
    Ok(Card {
        id: id.into(),
        title: title.into(),
        status,
        public,
        tags,
    })
}
