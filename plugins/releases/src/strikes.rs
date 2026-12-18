//! Unlock limits (SECURITY-REVIEW-2 R1, R6). Per client: a refused code costs a strike,
//! a good code costs nothing. Process-wide: a soft ceiling on refusals per minute (over
//! it every refusal costs a client's whole allowance) and a HARD cap on grant mints per
//! hour, checked before the insert so `releases_grants` grows by at most that much.
//! Clients are kept only as salted digests, in memory, bounded; nothing is logged.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Mutex;

use axum::extract::{ConnectInfo, Request};
use sha2::{Digest, Sha256};

use crate::{Error, Result};

/// Refused codes a client may send in a burst (R1).
pub const STRIKES: u32 = 10;
/// One strike comes back every 10 s.
pub const STRIKE_REFILL_MS: i64 = 10_000;
/// Soft global ceiling on refused codes per minute; over it a refusal costs [`STRIKES`].
pub const UNLOCKS_PER_MIN: u32 = 120;
/// HARD process-wide cap on grants minted per clock hour (R6); over it `/unlock`
/// answers 429 + `Retry-After` and no grant row is written.
pub const GRANTS_PER_HOUR: u32 = 600;
/// Clients tracked at once; the least recently seen is dropped beyond it.
pub const MAX_CLIENTS: usize = 4096;
const HOUR_MS: i64 = 3_600_000;

/// A salted digest of the requesting client.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Client([u8; 32]);

/// Limiter state shared by every clone of a shelf.
pub(crate) struct Gate {
    salt: [u8; 32],
    clients: Mutex<HashMap<Client, (f64, i64)>>,
    refused: Mutex<(i64, u32)>,
    minted: Mutex<(i64, u32)>,
}

impl Gate {
    pub(crate) fn new() -> Self {
        // No RNG: an unsalted digest still keeps raw addresses out of memory.
        let salt = crate::secret::random(32)
            .ok()
            .and_then(|b| b.try_into().ok())
            .unwrap_or([0; 32]);
        Self {
            salt,
            clients: Mutex::new(HashMap::new()),
            refused: Mutex::new((i64::MIN, 0)),
            minted: Mutex::new((i64::MIN, 0)),
        }
    }

    /// The client the host resolved (its Anansi layer rewrites the peer, proxy-aware).
    pub(crate) fn client(&self, req: &Request) -> Client {
        let ip = req
            .extensions()
            .get::<ConnectInfo<SocketAddr>>()
            .map_or_else(|| "?".to_string(), |c| c.0.ip().to_string());
        let mut h = Sha256::new();
        h.update(self.salt);
        h.update(ip.as_bytes());
        Client(h.finalize().into())
    }

    /// `Some(ms until the next strike)` while `c` has none left.
    pub(crate) fn blocked(&self, c: Client, now: i64) -> Option<u64> {
        let Ok(m) = self.clients.lock() else {
            return Some(1000);
        };
        let used = m.get(&c).map_or(0.0, |&(u, at)| decay(u, at, now));
        let over = used - f64::from(STRIKES - 1);
        (over > 0.0).then(|| (over * STRIKE_REFILL_MS as f64).ceil().max(1.0) as u64)
    }

    /// Charge `c` for one refused code (a whole allowance while strained).
    pub(crate) fn strike(&self, c: Client, now: i64) {
        let cost = if self.over_minute(now) { STRIKES } else { 1 };
        let Ok(mut m) = self.clients.lock() else {
            return;
        };
        let used = m.get(&c).map_or(0.0, |&(u, at)| decay(u, at, now));
        if !m.contains_key(&c) && m.len() >= MAX_CLIENTS {
            let oldest = m.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| *k);
            oldest.map(|k| m.remove(&k));
        }
        let used = (used + f64::from(cost)).min(f64::from(STRIKES));
        m.insert(c, (used, now));
    }

    fn over_minute(&self, now: i64) -> bool {
        let Ok(mut w) = self.refused.lock() else {
            return true;
        };
        if now.saturating_sub(w.0) >= 60_000 {
            *w = (now, 0);
        }
        w.1 = w.1.saturating_add(1);
        w.1 > UNLOCKS_PER_MIN
    }

    /// Take one mint from this hour's [`GRANTS_PER_HOUR`]; [`Error::Saturated`] when none
    /// is left (nothing is taken then).
    pub(crate) fn mint(&self, now: i64) -> Result<()> {
        let Ok(mut w) = self.minted.lock() else {
            return Err(Error::Saturated(60));
        };
        let start = now - now.rem_euclid(HOUR_MS);
        if w.0 != start {
            *w = (start, 0);
        }
        if w.1 >= GRANTS_PER_HOUR {
            let secs = (start + HOUR_MS - now).div_euclid(1000).max(1);
            return Err(Error::Saturated(u64::try_from(secs).unwrap_or(1)));
        }
        w.1 += 1;
        Ok(())
    }
}

fn decay(used: f64, at: i64, now: i64) -> f64 {
    let back = now.saturating_sub(at).max(0) as f64 / STRIKE_REFILL_MS as f64;
    (used - back).max(0.0)
}
