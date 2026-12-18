//! Token buckets keyed by [`Hashed`] ids, with a hard cap on tracked keys.

use super::key::Hashed;
use std::collections::HashMap;

/// A bucket shape: `burst` tokens, refilled at `per_sec` tokens per second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limit {
    /// Largest burst allowed (bucket size).
    pub burst: u32,
    /// Refill rate in tokens per second; must be above zero.
    pub per_sec: f64,
}

#[derive(Debug, Clone, Copy)]
struct State {
    tokens: f64,
    last_ms: u64,
}

/// Buckets for many keys. At `max_keys` the least recently seen key is evicted, so
/// memory stays bounded no matter how many clients appear.
#[derive(Debug)]
pub struct Buckets {
    limit: Limit,
    max_keys: usize,
    map: HashMap<Hashed, State>,
}

impl Buckets {
    /// Empty set of buckets sharing one `limit`.
    pub fn new(limit: Limit, max_keys: usize) -> Self {
        Self {
            limit,
            max_keys: max_keys.max(1),
            map: HashMap::new(),
        }
    }

    /// Number of keys tracked right now.
    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// True when no key is tracked.
    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    /// Take one token for `key` at `now_ms`. `Err(ms)` says how long until one is free.
    pub fn take(&mut self, key: Hashed, now_ms: u64) -> Result<(), u64> {
        let burst = f64::from(self.limit.burst);
        let rate = self.limit.per_sec.max(f64::MIN_POSITIVE);
        if !self.map.contains_key(&key) && self.map.len() >= self.max_keys {
            self.evict_oldest();
        }
        let st = self.map.entry(key).or_insert(State {
            tokens: burst,
            last_ms: now_ms,
        });
        let elapsed = now_ms.saturating_sub(st.last_ms);
        let refill = elapsed as f64 / 1000.0 * rate;
        st.tokens = (st.tokens + refill).min(burst);
        st.last_ms = st.last_ms.max(now_ms);
        if st.tokens >= 1.0 {
            st.tokens -= 1.0;
            return Ok(());
        }
        let wait = ((1.0 - st.tokens) / rate * 1000.0).ceil();
        let wait = wait as u64; // finite and positive: rate > 0, tokens < 1
        Err(wait.max(1))
    }

    fn evict_oldest(&mut self) {
        let oldest = self
            .map
            .iter()
            .min_by_key(|(_, s)| s.last_ms)
            .map(|(k, _)| *k);
        if let Some(k) = oldest {
            self.map.remove(&k);
        }
    }
}
