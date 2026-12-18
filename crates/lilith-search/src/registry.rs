//! The registry: fan out, merge by score, cap.

use std::sync::Arc;

use crate::{Expr, Hit, Result, Searchable, Sink};

/// Most hits one query returns.
pub const LIMIT: usize = 50;

/// Every registered [`Searchable`], in registration order. Cheap to clone.
#[derive(Clone, Default)]
pub struct Search {
    sources: Vec<Arc<dyn Searchable>>,
}

impl std::fmt::Debug for Search {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.kinds()).finish()
    }
}

impl Search {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a source (a later source with the same kind is ignored).
    pub fn with(mut self, s: Arc<dyn Searchable>) -> Self {
        if !self.kinds().contains(&s.kind()) {
            self.sources.push(s);
        }
        self
    }

    pub fn kinds(&self) -> Vec<&'static str> {
        self.sources.iter().map(|s| s.kind()).collect()
    }

    /// Hits for raw `q` from the sources whose kind is in `kinds`, best score first
    /// (ties: kind, then id), at most `limit.min(LIMIT)`. Empty when `q` has no term.
    pub fn query(&self, q: &str, kinds: &[&str], limit: usize) -> Result<Vec<Hit>> {
        let Some(expr) = Expr::parse(q) else {
            return Ok(Vec::new());
        };
        let cap = limit.min(LIMIT);
        let mut hits = Vec::new();
        for s in self.sources.iter().filter(|s| kinds.contains(&s.kind())) {
            hits.extend(s.query(&expr, cap)?);
        }
        hits.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.id.cmp(&b.id))
        });
        hits.truncate(cap);
        Ok(hits)
    }

    /// Rebuild the sources whose kind is in `kinds`, each reporting into `sink`.
    pub fn rebuild(&self, kinds: &[&str], sink: &mut dyn Sink) -> Result<()> {
        for s in self.sources.iter().filter(|s| kinds.contains(&s.kind())) {
            s.rebuild(sink)?;
        }
        Ok(())
    }
}
