//! `Links` blocks: a titled list of links. Caps are checked by `validate` (typed error,
//! never truncated); render drops any item whose href fails the URL guard and counts it.
//! No favicons, no remote images, no click tracking: the href is emitted as given.
use super::block::Block;
use super::url::{esc, safe_href};
use serde::{Deserialize, Serialize};

/// Most items in one `Links` block.
pub const LINKS_MAX_ITEMS: usize = 64;
/// Longest label (and title) in chars.
pub const LINKS_MAX_LABEL: usize = 80;
/// Longest note in chars.
pub const LINKS_MAX_NOTE: usize = 140;

/// One entry of a `Links` block.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkItem {
    pub label: String,
    pub href: String,
    #[serde(default)]
    pub note: Option<String>,
}

/// Why a `Links` block was refused at validate. `item` is the 0-based index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinksError {
    TooManyItems { count: usize },
    TitleTooLong { chars: usize },
    EmptyLabel { item: usize },
    LabelTooLong { item: usize, chars: usize },
    NoteTooLong { item: usize, chars: usize },
}

impl std::fmt::Display for LinksError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "links block over cap: {self:?}")
    }
}

impl std::error::Error for LinksError {}

/// Rendered HTML plus the warning count of items dropped for a refused href.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinksHtml {
    pub html: String,
    pub dropped: usize,
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// Caps for one item, `None` when it is within them.
fn item_err(i: usize, it: &LinkItem) -> Option<LinksError> {
    let (l, n) = (chars(&it.label), it.note.as_deref().map_or(0, chars));
    if it.label.trim().is_empty() {
        Some(LinksError::EmptyLabel { item: i })
    } else if l > LINKS_MAX_LABEL {
        Some(LinksError::LabelTooLong { item: i, chars: l })
    } else if n > LINKS_MAX_NOTE {
        Some(LinksError::NoteTooLong { item: i, chars: n })
    } else {
        None
    }
}

/// Validate caps: item count, title, every label and note.
pub fn validate_links(title: Option<&str>, items: &[LinkItem]) -> Result<(), LinksError> {
    if items.len() > LINKS_MAX_ITEMS {
        return Err(LinksError::TooManyItems { count: items.len() });
    }
    if let Some(c) = title.map(chars).filter(|c| *c > LINKS_MAX_LABEL) {
        return Err(LinksError::TitleTooLong { chars: c });
    }
    match items.iter().enumerate().find_map(|(i, it)| item_err(i, it)) {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// An http(s) or mailto href (already guarded): it leaves the site.
fn absolute(h: &str) -> bool {
    let head = &h[..h.find(['/', '?', '#']).unwrap_or(h.len())];
    head.contains(':')
}

fn item(it: &LinkItem) -> Option<String> {
    let h = safe_href(&it.href)?;
    let rel = if absolute(&h) {
        "noopener nofollow ugc"
    } else {
        "noopener"
    };
    let note = it
        .note
        .as_deref()
        .filter(|n| !n.is_empty())
        .map(|n| format!(" <span class=\"li-link-note\">{}</span>", esc(n)))
        .unwrap_or_default();
    Some(format!(
        "<li data-reveal><a class=\"li-link\" href=\"{}\" rel=\"{rel}\">{}</a>{note}</li>",
        esc(&h),
        esc(&it.label)
    ))
}

/// Render a `Links` block. An unvalidated block renders nothing (dropped = item count).
pub fn render_links(title: Option<&str>, items: &[LinkItem]) -> LinksHtml {
    if validate_links(title, items).is_err() {
        return LinksHtml {
            html: String::new(),
            dropped: items.len(),
        };
    }
    let kept: Vec<String> = items.iter().filter_map(item).collect();
    let dropped = items.len() - kept.len();
    let t = title.filter(|t| !t.trim().is_empty());
    let label = esc(t.unwrap_or("Links"));
    let head = t
        .map(|t| format!("<h2>{}</h2>", esc(t)))
        .unwrap_or_default();
    let html = format!(
        "<nav class=\"li-links\" aria-label=\"{label}\">{head}<ul>{}</ul></nav>",
        kept.concat()
    );
    LinksHtml { html, dropped }
}

impl Block {
    /// The `Links` render with its dropped-item warning; `None` for other blocks.
    pub fn links_render(&self) -> Option<LinksHtml> {
        match self {
            Block::Links { title, items } => Some(render_links(title.as_deref(), items)),
            _ => None,
        }
    }

    /// Cap check for a `Links` block; other blocks are always `Ok`.
    pub fn validate_links(&self) -> Result<(), LinksError> {
        match self {
            Block::Links { title, items } => validate_links(title.as_deref(), items),
            _ => Ok(()),
        }
    }
}
