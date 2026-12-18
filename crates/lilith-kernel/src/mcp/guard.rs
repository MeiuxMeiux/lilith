//! SEC-M M2: the `POST /mcp` guard. A per-token call budget (token buckets keyed by the
//! salted hash of the presented token; over it, 429 + `Retry-After`) and a bounded
//! audit of refusals (bad or missing token, over budget), which never reach `Server`.
//!
//! Refusals are summarised per (reason, token prefix, IP hash) and minute: the first
//! one in a window writes an `mcp.refused` row (`count: 1`); the rest are counted in
//! memory and written as one `summary` row with the window's total once the window has
//! closed (on the next refusal of any key). At most two rows per key per minute, and at
//! most `MAX_KEYS` keys (overflow shares one `*` key). The token prefix is the public
//! lookup id (`lat_<prefix>_...`); the secret, the raw IP and the request are never kept.

use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};

use lilith_store::Store;

use crate::audit::{self, Event};
use crate::limits::{Buckets, Clock, Hashed, Limit, Salt};

/// Audit action of a refused-request summary row.
pub const REFUSED_ACTION: &str = "mcp.refused";
/// Summary window.
pub const WINDOW_MS: u64 = 60_000;
/// Refusal keys tracked at once (budget buckets share the cap).
pub const MAX_KEYS: usize = 1024;

/// `(reason, token prefix, ip hash)`.
type Key = (&'static str, String, String);

/// Shared by every request on one route (clones of the `Arc`).
pub struct Guard {
    store: Store,
    salt: Salt,
    clock: Arc<dyn Clock>,
    budget: Mutex<Buckets>,
    refused: Mutex<HashMap<Key, (u64, u64)>>,
}

impl std::fmt::Debug for Guard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Guard").finish_non_exhaustive()
    }
}

impl Guard {
    /// `budget` per presented token; the salt is per boot ([`Salt::generate`]).
    pub fn new(store: Store, salt: Salt, clock: Arc<dyn Clock>, budget: Limit) -> Self {
        let budget = Mutex::new(Buckets::new(budget, MAX_KEYS));
        #[rustfmt::skip]
        return Self { store, salt, clock, budget, refused: Mutex::new(HashMap::new()) };
    }

    /// Salted hash of the client IP (32 hex); an unknown client shares one value.
    pub fn ip_hash(&self, ip: Option<IpAddr>) -> String {
        let h = ip.map_or_else(
            || Hashed(self.salt.digest("ip?", b"")),
            |ip| self.salt.hash_ip(ip),
        );
        h.0[..16].iter().map(|b| format!("{b:02x}")).collect()
    }

    /// Take one call from `token`'s budget; `Err(ms)` until the next one is free.
    pub fn spend(&self, token: &str) -> Result<(), u64> {
        let key = Hashed(self.salt.digest("mcp-token", token.as_bytes()));
        let now = self.clock.now_ms();
        match self.budget.lock() {
            Ok(mut g) => g.take(key, now),
            Err(_) => Err(1000),
        }
    }

    /// Note one refusal; returns how many audit rows it wrote (0, 1 or more).
    pub fn refused(
        &self,
        reason: &'static str,
        token: Option<&str>,
        ip: &str,
    ) -> Result<usize, String> {
        let prefix = token
            .and_then(|t| t.strip_prefix("lat_"))
            .and_then(|r| r.split_once('_'))
            .map_or("none", |(p, _)| p);
        let w = self.clock.now_ms() / WINDOW_MS;
        let mut rows = Vec::new();
        {
            let mut g = self.refused.lock().map_err(|_| "mcp guard poisoned")?;
            g.retain(|k, (win, n)| {
                let open = *win >= w;
                if !open && *n > 1 {
                    rows.push(row(k, *win, *n, true));
                }
                open
            });
            let mut key = (reason, prefix.to_string(), ip.to_string());
            if !g.contains_key(&key) && g.len() >= MAX_KEYS {
                key = (reason, "*".into(), "*".into());
            }
            match g.get_mut(&key) {
                Some((_, n)) => *n += 1,
                None => {
                    rows.push(row(&key, w, 1, false));
                    g.insert(key, (w, 1));
                }
            }
        }
        for (target, data) in &rows {
            #[rustfmt::skip]
            let ev = Event { actor: "agent:unverified", action: REFUSED_ACTION, target, data };
            audit::append(&self.store, ev).map_err(|e| e.to_string())?;
        }
        Ok(rows.len())
    }
}

/// `(target, data)` of one refusal row.
fn row(k: &Key, window: u64, count: u64, summary: bool) -> (String, String) {
    // reason is a fixed word, ip is hex, the rest are numbers.
    let data = format!(
        "{{\"reason\":\"{}\",\"ip\":\"{}\",\"window_ms\":{},\"count\":{count},\"summary\":{summary}}}",
        k.0,
        k.2,
        window * WINDOW_MS
    );
    (format!("token:{}", k.1), data)
}
