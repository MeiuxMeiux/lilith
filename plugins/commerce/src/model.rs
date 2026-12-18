//! The commerce service handle, its config and the injected clock.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use lilith_store::PluginStore;

use crate::error::{ms, Result};
use crate::order_email::MemberEmails;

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

/// Commerce limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Config {
    /// How long a stock reservation lives before it expires (status change).
    pub reservation_ttl_ms: u64,
    /// How long a cart stays open after it is created (then status `expired`).
    pub cart_ttl_ms: u64,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            reservation_ttl_ms: 15 * 60_000,
            cart_ttl_ms: 7 * 24 * 3_600_000,
        }
    }
}

/// Catalog, stock and orders on a lilith-store database migrated with the plugin's
/// migrations. Every write is one `BEGIN IMMEDIATE` transaction on the host-built
/// [`PluginStore`] walled to `commerce_` (SECURITY-REVIEW-1 P9); member emails come
/// through the host's [`MemberEmails`] port.
#[derive(Clone)]
pub struct Commerce {
    pub(crate) store: PluginStore,
    pub(crate) members: Option<Arc<dyn MemberEmails>>,
    pub(crate) clock: Clock,
    pub(crate) cfg: Config,
}

impl std::fmt::Debug for Commerce {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Commerce").field("cfg", &self.cfg).finish()
    }
}

impl Commerce {
    /// System clock.
    pub fn new(store: PluginStore, cfg: Config) -> Self {
        Self::with_clock(store, cfg, system_clock())
    }

    pub fn with_clock(store: PluginStore, cfg: Config, clock: Clock) -> Self {
        let members = None;
        Self {
            store,
            members,
            clock,
            cfg,
        }
    }

    /// Host side: the port member profile emails are read through.
    pub fn with_members(mut self, port: Arc<dyn MemberEmails>) -> Self {
        self.members = Some(port);
        self
    }

    pub fn config(&self) -> Config {
        self.cfg
    }

    pub(crate) fn now(&self) -> Result<i64> {
        ms((self.clock)())
    }

    pub(crate) fn expiry(&self, now: i64) -> Result<i64> {
        plus(now, self.cfg.reservation_ttl_ms)
    }

    pub(crate) fn cart_expiry(&self, now: i64) -> Result<i64> {
        plus(now, self.cfg.cart_ttl_ms)
    }
}

fn plus(now: i64, ttl: u64) -> Result<i64> {
    ms(u64::try_from(now).unwrap_or(0).saturating_add(ttl))
}
