//! Value types: who holds credits, the plugin's limits, the clock and a granted hold.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use lilith_store::Ulid;

use crate::{CreditError, Result};

/// One UTC day in milliseconds. Day numbers are `ms / DAY_MS` (UTC by construction).
pub const DAY_MS: u64 = 86_400_000;
/// Guest holder keys start with this; member ids may not.
pub const GUEST_PREFIX: &str = "guest:";

/// Milliseconds since the Unix epoch. Injected so tests never sleep.
pub type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

/// The real clock.
pub fn system_clock() -> Clock {
    Arc::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
    })
}

/// Who holds credits: a member id, or a guest id with its own (lower) caps.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Holder {
    key: String,
    guest: bool,
}

impl Holder {
    /// A signed-in member. Empty ids and ids that look like guests are refused.
    pub fn member(id: &str) -> Result<Self> {
        if id.is_empty() || id.starts_with(GUEST_PREFIX) {
            return Err(CreditError::Invalid(format!("bad member id {id:?}")));
        }
        Ok(Self {
            key: id.into(),
            guest: false,
        })
    }

    /// A guest (anonymous visitor id); stored as `guest:<id>`.
    pub fn guest(id: &str) -> Result<Self> {
        if id.is_empty() {
            return Err(CreditError::Invalid("empty guest id".into()));
        }
        Ok(Self {
            key: format!("{GUEST_PREFIX}{id}"),
            guest: true,
        })
    }

    /// The stored holder key.
    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn is_guest(&self) -> bool {
        self.guest
    }
}

/// Limits. Caps count units reserved or settled per UTC day (released and expired
/// holds do not count). Guests get their own cap, never above the member cap.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// Daily free grant per member (0 = none); expires at the next UTC midnight.
    pub daily_member: u64,
    /// Daily free grant per guest (0 = none).
    pub daily_guest: u64,
    pub member_day_cap: u64,
    pub guest_day_cap: u64,
    /// All holders together, per UTC day.
    pub global_day_cap: u64,
    /// An unsettled hold expires (gives its units back) after this long.
    pub hold_ttl_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            daily_member: 10,
            daily_guest: 3,
            member_day_cap: 200,
            guest_day_cap: 20,
            global_day_cap: 10_000,
            hold_ttl_ms: 15 * 60 * 1000,
        }
    }
}

impl Config {
    /// Clamp the guest cap to the member cap and the TTL to at least 1 ms.
    pub fn normalized(mut self) -> Self {
        self.guest_day_cap = self.guest_day_cap.min(self.member_day_cap);
        self.hold_ttl_ms = self.hold_ttl_ms.max(1);
        self
    }
}

/// One spend request: `units` of `feature` for `holder`. With `needs_entitlement`,
/// the holder must also hold a live entitlement for `feature`.
#[derive(Debug, Clone, Copy)]
pub struct Spend<'a> {
    pub holder: &'a Holder,
    pub feature: &'a str,
    pub units: u64,
    pub needs_entitlement: bool,
}

/// A granted reservation. Close it with settle, release or let it expire.
#[must_use = "a hold must be settled or released"]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hold {
    pub id: Ulid,
    pub units: u64,
}

/// Where an entitlement row came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Purchase,
    Admin,
}

impl Source {
    pub fn as_str(self) -> &'static str {
        match self {
            Source::Purchase => "purchase",
            Source::Admin => "admin",
        }
    }
}
