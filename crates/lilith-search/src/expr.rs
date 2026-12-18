//! The only way user text becomes an FTS5 expression.

/// Longest query accepted (characters) and most terms used.
pub const MAX_QUERY: usize = 200;
pub const MAX_TERMS: usize = 8;

/// A sanitised FTS5 expression: quoted terms, ANDed. Bind it as a parameter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expr(String);

impl Expr {
    /// Quote every whitespace-separated term that has a letter or digit (inner `"`
    /// doubled, control characters dropped, first [`MAX_QUERY`] chars, [`MAX_TERMS`]
    /// terms). `None` when nothing searchable is left.
    pub fn parse(input: &str) -> Option<Self> {
        let input: String = input
            .chars()
            .take(MAX_QUERY)
            .filter(|c| !c.is_control())
            .collect();
        let terms: Vec<String> = input
            .split_whitespace()
            .filter(|t| t.chars().any(char::is_alphanumeric))
            .take(MAX_TERMS)
            .map(|t| format!("\"{}\"", t.replace('"', "\"\"")))
            .collect();
        (!terms.is_empty()).then(|| Self(terms.join(" ")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
