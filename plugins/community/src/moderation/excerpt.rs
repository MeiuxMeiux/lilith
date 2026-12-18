//! Queue excerpts: a stored comment body (span JSON) reduced to plain text for the
//! moderation panel. Marks and links are dropped (the text stays as literal text, never
//! markup), whitespace is collapsed, and the result is capped at [`EXCERPT_CHARS`]
//! characters on a char boundary with an ellipsis. Hidden, deleted or malformed bodies
//! give "".

use lilith_skin::render::Span;

/// Most characters in one excerpt, ellipsis included.
pub const EXCERPT_CHARS: usize = 200;

/// Plain-text excerpt of a stored body; `gone` (hidden or deleted) gives "".
pub fn excerpt(body: &str, gone: bool) -> String {
    if gone {
        return String::new();
    }
    let Ok(spans) = serde_json::from_str::<Vec<Span>>(body) else {
        return String::new();
    };
    let text: String = spans.iter().map(|s| s.text.as_str()).collect();
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if folded.chars().count() <= EXCERPT_CHARS {
        return folded;
    }
    let mut cut: String = folded.chars().take(EXCERPT_CHARS - 1).collect();
    cut.truncate(cut.trim_end().len());
    cut.push('…');
    cut
}
