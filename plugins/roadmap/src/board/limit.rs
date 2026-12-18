//! Per-key fixed-window rate limit (votes per member).

use std::collections::HashMap;
use std::sync::Mutex;

use super::Clock;

/// Distinct keys tracked before expired windows are swept out.
const MAX_KEYS: usize = 10_000;

/// `max` events per key per `per_ms` milliseconds.
pub struct Limiter {
    max: u32,
    per_ms: i64,
    clock: Clock,
    state: Mutex<HashMap<String, (i64, u32)>>,
}

impl std::fmt::Debug for Limiter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Limiter")
            .field("max", &self.max)
            .field("per_ms", &self.per_ms)
            .finish()
    }
}

impl Limiter {
    pub fn new(max: u32, per_ms: i64, clock: Clock) -> Self {
        Self {
            max,
            per_ms,
            clock,
            state: Mutex::new(HashMap::new()),
        }
    }

    /// Count one event for `key`; false once its window is full.
    pub fn admit(&self, key: &str) -> bool {
        let now = (self.clock)();
        let mut s = self.state.lock().unwrap_or_else(|p| p.into_inner());
        if s.len() >= MAX_KEYS && !s.contains_key(key) {
            s.retain(|_, w| now - w.0 < self.per_ms);
        }
        let w = s.entry(key.to_owned()).or_insert((now, 0));
        if now - w.0 >= self.per_ms {
            *w = (now, 0);
        }
        w.1 = w.1.saturating_add(1);
        w.1 <= self.max
    }
}
