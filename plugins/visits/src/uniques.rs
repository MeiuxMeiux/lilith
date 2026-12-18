//! Daily uniques in memory: a set of `sha256(salt, ip, ua)` (128 bits) for the current
//! UTC day only. The salt is random per day, lives only here and is never written, so
//! once the day turns the set and its salt are gone and nothing can be linked back.
//! The same salt keys a per-client, per-page view tally (OH-34), so one client cannot
//! inflate a page's views by reloading it.

use std::collections::{HashMap, HashSet};

use sha2::{Digest, Sha256};

/// Views one client may add to one page per day.
pub const VIEW_CAP: u32 = 50;
/// Most (client, page) keys tracked a day; past it views count uncapped (memory bound).
const VIEW_KEYS: usize = 200_000;

/// The current day's salt, seen set and per-client page views.
#[derive(Default)]
pub struct Uniques {
    day: Option<i64>,
    salt: [u8; 32],
    seen: HashSet<[u8; 16]>,
    views: HashMap<[u8; 16], u32>,
}

impl std::fmt::Debug for Uniques {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print the salt.
        write!(
            f,
            "Uniques {{ day: {:?}, n: {} }}",
            self.day,
            self.seen.len()
        )
    }
}

impl Uniques {
    /// Mark one visitor seen on `day`; a new day drops the set and draws a new salt.
    /// Returns the day's distinct count so far.
    pub fn see(&mut self, day: i64, ip: &str, ua: &str) -> usize {
        let Some(key) = self.key(day, &[ip, ua]) else {
            return 0;
        };
        self.seen.insert(key);
        self.seen.len()
    }

    /// Whether this client's view of `path` on `day` may count: false once it has
    /// counted [`VIEW_CAP`] times today.
    pub fn admit(&mut self, day: i64, ip: &str, ua: &str, path: &str) -> bool {
        let Some(key) = self.key(day, &[ip, ua, path]) else {
            return true;
        };
        if self.views.len() >= VIEW_KEYS && !self.views.contains_key(&key) {
            return true;
        }
        let n = self.views.entry(key).or_insert(0);
        *n = n.saturating_add(1);
        *n <= VIEW_CAP
    }

    /// The salted key of `parts` for `day`; a new day drops both tallies and draws a
    /// new salt. `None` without randomness (a fixed salt would make hashes linkable).
    fn key(&mut self, day: i64, parts: &[&str]) -> Option<[u8; 16]> {
        if self.day != Some(day) {
            self.day = Some(day);
            self.seen = HashSet::new();
            self.views = HashMap::new();
            if getrandom::fill(&mut self.salt).is_err() {
                self.day = None;
                return None;
            }
        }
        let mut h = Sha256::new();
        h.update(self.salt);
        for part in parts {
            h.update((part.len() as u64).to_le_bytes());
            h.update(part.as_bytes());
        }
        let mut key = [0u8; 16];
        key.copy_from_slice(&h.finalize()[..16]);
        Some(key)
    }

    /// The day the set belongs to.
    pub fn day(&self) -> Option<i64> {
        self.day
    }
}
