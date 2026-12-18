//! The calendar's own tables: booked entries (ics-out) and feed tokens. Rendering and
//! the [`crate::IcsOut`] provider live in `feed.rs`.

use std::sync::Arc;

use lilith_store::Store;
use sha2::{Digest, Sha256};

use crate::error::{CalError, Result};
use crate::provider::Entry;

/// Feed keeps entries that ended at most this long ago.
pub const FEED_PAST_MS: i64 = 30 * 86_400_000;
/// Longest summary, place or contact kept.
pub const MAX_FIELD: usize = 500;
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

/// The calendar over the host store.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds a clock closure
pub struct Calendar {
    pub(crate) store: Store,
    pub(crate) clock: Clock,
    product: String,
    domain: String,
}

pub(crate) fn sha_hex(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn field(s: &str) -> Result<String> {
    if s.len() > MAX_FIELD {
        return Err(CalError::Invalid("field too long".into()));
    }
    Ok(s.to_string())
}

impl Calendar {
    /// `product` names the feed; `domain` makes UIDs globally unique.
    pub fn new(store: Store, clock: Clock, product: &str, domain: &str) -> Self {
        let (product, domain) = (product.to_string(), domain.to_string());
        Self {
            store,
            clock,
            product,
            domain,
        }
    }
    pub(crate) fn names(&self) -> (&str, &str) {
        (&self.product, &self.domain)
    }
    pub fn now(&self) -> i64 {
        (self.clock)()
    }

    /// Insert or update (SEQUENCE + 1, confirmed again) one entry.
    pub fn upsert_entry(&self, e: &Entry) -> Result<()> {
        if e.uid.is_empty() || e.uid.len() > 128 {
            return Err(CalError::Invalid("uid".into()));
        }
        let (s, p, c) = (field(&e.summary)?, field(&e.place)?, field(&e.contact)?);
        let sql = "INSERT INTO calendar_entries
            (uid, start_ms, end_ms, summary, place, contact, status, seq, updated_ms)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'confirmed', 0, ?7)
            ON CONFLICT (uid) DO UPDATE SET start_ms = ?2, end_ms = ?3, summary = ?4,
            place = ?5, contact = ?6, status = 'confirmed', seq = seq + 1, updated_ms = ?7";
        let args = (&e.uid, e.span.start_ms, e.span.end_ms, s, p, c, self.now());
        self.store.write(|t| t.execute(sql, args))?;
        Ok(())
    }

    /// Cancel one entry (kept, STATUS:CANCELLED); unknown uids are a no-op.
    pub fn cancel_entry(&self, uid: &str) -> Result<()> {
        let sql = "UPDATE calendar_entries SET status = 'cancelled', seq = seq + 1,
            updated_ms = ?2 WHERE uid = ?1 AND status <> 'cancelled'";
        self.store.write(|t| t.execute(sql, (uid, self.now())))?;
        Ok(())
    }

    /// Mint a new feed token, revoking every live one. Returns the token (shown once).
    pub fn rotate_token(&self) -> Result<String> {
        let mut raw = [0u8; 16];
        getrandom::fill(&mut raw).map_err(|e| CalError::Invalid(e.to_string()))?;
        let token: String = raw.iter().map(|b| format!("{b:02x}")).collect();
        let now = self.now();
        self.store.write(|t| {
            let revoke = "UPDATE calendar_feed_tokens SET revoked_ms = ?1 WHERE revoked_ms IS NULL";
            t.execute(revoke, [now])?;
            let add = "INSERT INTO calendar_feed_tokens (hash, created_ms) VALUES (?1, ?2)";
            t.execute(add, (sha_hex(&token), now))
        })?;
        Ok(token)
    }

    /// The feed for `token`, or `None` when it is unknown or revoked.
    pub fn feed(&self, token: &str) -> Result<Option<String>> {
        if token.len() != 32 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Ok(None);
        }
        let sql = "SELECT 1 FROM calendar_feed_tokens WHERE hash = ?1 AND revoked_ms IS NULL";
        let live = self
            .store
            .read(|t| t.opt::<(i64,)>(sql, [sha_hex(token)]))?;
        if live.is_none() {
            return Ok(None);
        }
        Ok(Some(self.render()?))
    }
}
