//! Search over the live FTS5 table. User input is never parsed as FTS syntax: each
//! whitespace-separated term becomes a double-quoted string (inner quotes doubled), so
//! `NEAR`, `OR`, `*`, `"` and `(` are literal words. The query is a bound parameter.
//! Hits are re-checked against visibility and capped; the route adds a rate limit.

use std::collections::BTreeMap;
use std::sync::Mutex;

use lilith_store::params;
use serde::Serialize;

use super::{fts, visible, Discover, Result};
use crate::tree::Clock;

/// Longest query read (characters) and most terms used.
pub const MAX_QUERY: usize = 200;
pub const MAX_TERMS: usize = 8;

/// One search hit.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    pub id: String,
    pub title: String,
    pub url: String,
    pub summary: String,
}

/// The FTS5 expression for raw input: quoted terms ANDed, or `None` if no term has a
/// letter or digit (the tokenizer would drop it anyway).
pub fn fts_query(input: &str) -> Option<String> {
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
    (!terms.is_empty()).then(|| terms.join(" "))
}

impl Discover {
    /// Up to `limit` (at most the configured cap) visible hits, best first.
    pub fn search(&self, q: &str, limit: usize) -> Result<Vec<Hit>> {
        let Some(expr) = fts_query(q) else {
            return Ok(Vec::new());
        };
        let cap = limit.min(self.cfg().search_cap);
        let base = &self.cfg().base;
        self.read(|c| {
            let Some(n) = fts::current(c)? else {
                return Ok(Vec::new());
            };
            let t = fts::table(n);
            let sql = format!(
                "SELECT node_id, title, summary FROM {t} WHERE {t} MATCH ?1
                 ORDER BY rank, node_id LIMIT ?2"
            );
            let fetch = i64::try_from(cap.saturating_mul(4)).unwrap_or(i64::MAX);
            let rows: Vec<(String, String, String)> = c.all(&sql, params![expr, fetch])?;
            let vis: BTreeMap<String, String> =
                visible(c)?.into_iter().map(|e| (e.id, e.path)).collect();
            Ok(rows
                .into_iter()
                .filter_map(|(id, title, summary)| {
                    let url = base.page(vis.get(&id)?);
                    Some(Hit {
                        id,
                        title,
                        url,
                        summary,
                    })
                })
                .take(cap)
                .collect())
        })
    }
}

/// Fixed-window rate limit shared by one plugin instance's search route.
pub struct Window {
    max: u32,
    per_ms: i64,
    clock: Clock,
    state: Mutex<(i64, u32)>,
}

impl std::fmt::Debug for Window {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Window")
            .field("max", &self.max)
            .field("per_ms", &self.per_ms)
            .finish()
    }
}

impl Window {
    /// `max` requests per `per_ms` milliseconds on `clock`.
    pub fn new(max: u32, per_ms: i64, clock: Clock) -> Self {
        let start = clock();
        Self {
            max,
            per_ms,
            clock,
            state: Mutex::new((start, 0)),
        }
    }

    /// Count one request; false once the window is full.
    pub fn admit(&self) -> bool {
        let now = (self.clock)();
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if now - s.0 >= self.per_ms {
            *s = (now, 0);
        }
        s.1 = s.1.saturating_add(1);
        s.1 <= self.max
    }
}
