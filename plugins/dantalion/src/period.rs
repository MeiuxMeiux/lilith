//! Aggregation periods: fixed-width buckets in unix seconds (months are 30 days).

use serde::Serialize;

/// Bucket width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Period {
    All,
    Day,
    Week,
    Month,
}

impl Period {
    pub fn parse(s: &str) -> Option<Self> {
        [Self::All, Self::Day, Self::Week, Self::Month]
            .into_iter()
            .find(|p| p.as_str() == s)
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Day => "day",
            Self::Week => "week",
            Self::Month => "month",
        }
    }
    /// The bucket `[from, to)` (unix seconds) holding `t`. Months are 30 days.
    pub fn span(self, t: i64) -> (i64, i64) {
        let w = match self {
            Self::All => return (0, i64::MAX),
            Self::Day => 86_400,
            Self::Week => 7 * 86_400,
            Self::Month => 30 * 86_400,
        };
        let from = t.div_euclid(w) * w;
        (from, from + w)
    }
}
