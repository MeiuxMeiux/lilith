//! The menu a numbered list (or a row of buttons) offered, and reading a reply against it.

/// What the numbers in the last message meant.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Menu {
    /// Index in `choices` of entry 1.
    pub offset: usize,
    pub count: usize,
    /// "0. More" (or a More button) was offered.
    pub more: bool,
}

/// Map a typed reply ("3", "#3", " 3. ") to an index into `choices`; `Some(None)` = More.
pub fn pick(m: Menu, input: &str) -> Option<Option<usize>> {
    let s = input
        .trim()
        .trim_start_matches('#')
        .trim_end_matches('.')
        .trim();
    let n: usize = s.parse().ok()?;
    match n {
        0 if m.more => Some(None),
        n if n >= 1 && n <= m.count => Some(Some(m.offset + n - 1)),
        _ => None,
    }
}
