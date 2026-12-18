//! Adapters by kind, and what one worker step did.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::contract::Adapter;

/// Adapters by kind (the outbox row's `channel`).
#[derive(Clone, Default)]
pub struct Registry(BTreeMap<String, Arc<dyn Adapter>>);

impl Registry {
    pub fn with(mut self, a: Arc<dyn Adapter>) -> Self {
        self.0.insert(a.kind().to_owned(), a);
        self
    }
}

/// What one step did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stepped {
    pub sent: usize,
    pub retried: usize,
    pub held: usize,
    pub failed: usize,
}

impl Registry {
    pub(crate) fn get(&self, kind: &str) -> Option<&Arc<dyn Adapter>> {
        self.0.get(kind)
    }
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.0.keys()).finish()
    }
}
