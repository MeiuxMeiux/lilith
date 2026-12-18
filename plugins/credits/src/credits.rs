//! The credits service: balances, the lazy daily grant, purchased packs, admin grants.
//!
//! Balance = unexpired grants minus what settled and live holds drew from them. Holds
//! draw from the oldest-expiring grants first (never-expiring last), so units that are
//! about to lapse are spent before units that keep.

use lilith_store::{Conn, PluginStore, Ulid};

use crate::model::{system_clock, Clock, Config, Holder, DAY_MS};
use crate::{positive, sql_int, unsigned, Result};

/// Credits on a lilith-store database migrated with the plugin's migrations, through
/// the host-built handle walled to `credits_` (SECURITY-REVIEW-1 P9); admin-grant audit
/// rows go through the handle's host sink.
#[derive(Clone)]
pub struct Credits {
    pub(crate) store: PluginStore,
    pub(crate) clock: Clock,
    pub(crate) cfg: Config,
}

impl std::fmt::Debug for Credits {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Credits").field("cfg", &self.cfg).finish()
    }
}

impl Credits {
    /// System clock.
    pub fn new(store: PluginStore, cfg: Config) -> Self {
        Self::with_clock(store, cfg, system_clock())
    }

    pub fn with_clock(store: PluginStore, cfg: Config, clock: Clock) -> Self {
        Self {
            store,
            clock,
            cfg: cfg.normalized(),
        }
    }

    pub fn config(&self) -> Config {
        self.cfg
    }

    pub(crate) fn now(&self) -> Result<i64> {
        sql_int((self.clock)())
    }

    /// Spendable units now. Grants today's daily free units first if not yet granted
    /// (idempotent: one per holder per UTC day, even under concurrent first reads).
    pub fn balance(&self, h: &Holder) -> Result<u64> {
        let now = self.now()?;
        Ok(self.store.write(|t| {
            crate::settle::sweep(t, now)?;
            self.ensure_daily(t, h, now)?;
            Ok(available(t, h.key(), now)?.iter().map(|g| g.1).sum())
        })?)
    }

    /// Record a purchased pack. Idempotent on `order_ref`: a replayed order returns
    /// `false` and adds nothing.
    pub fn purchase(
        &self,
        h: &Holder,
        order_ref: &str,
        units: u64,
        expires_ms: Option<u64>,
    ) -> Result<bool> {
        self.grant(h, "purchase", order_ref, units, expires_ms)
    }

    /// An admin grant; `admin` is the granting admin's id (kept as the row's ref).
    pub fn admin_grant(
        &self,
        h: &Holder,
        admin: &str,
        units: u64,
        expires_ms: Option<u64>,
    ) -> Result<()> {
        self.grant(h, "admin", admin, units, expires_ms).map(|_| ())
    }

    fn grant(&self, h: &Holder, kind: &str, r: &str, units: u64, exp: Option<u64>) -> Result<bool> {
        let units = positive(units)?;
        let exp = exp.map(sql_int).transpose()?;
        let now = self.now()?;
        let n = self.store.write(|t| {
            t.execute(
                "INSERT OR IGNORE INTO credits_grants
                 (id, holder, kind, units, day, ref, created_ms, expires_ms)
                 VALUES (?1, ?2, ?3, ?4, NULL, ?5, ?6, ?7)",
                (Ulid::new(), h.key(), kind, units, r, now, exp),
            )
        })?;
        Ok(n == 1)
    }

    /// Insert today's daily free grant unless it exists (unique index on holder, day).
    pub(crate) fn ensure_daily(
        &self,
        t: &Conn<'_>,
        h: &Holder,
        now: i64,
    ) -> lilith_store::Result<()> {
        let units = if h.is_guest() {
            self.cfg.daily_guest
        } else {
            self.cfg.daily_member
        };
        let Ok(units @ 1..) = i64::try_from(units) else {
            return Ok(());
        };
        let day = now / DAY_MS as i64;
        let expires = (day + 1) * DAY_MS as i64;
        t.execute(
            "INSERT OR IGNORE INTO credits_grants
             (id, holder, kind, units, day, ref, created_ms, expires_ms)
             VALUES (?1, ?2, 'daily_free', ?3, ?4, NULL, ?5, ?6)",
            (Ulid::new(), h.key(), units, day, now, expires),
        )?;
        Ok(())
    }
}

/// Unexpired grants with units left, in spend order: (grant id, units left).
pub(crate) fn available(
    t: &Conn<'_>,
    holder: &str,
    now: i64,
) -> lilith_store::Result<Vec<(String, u64)>> {
    let rows = t.all::<(String, i64)>(
        "SELECT g.id, g.units - COALESCE((SELECT SUM(d.units) FROM credits_draws d
             JOIN credits_holds h ON h.id = d.hold_id WHERE d.grant_id = g.id
             AND (h.status = 'settled' OR (h.status = 'reserved' AND h.expires_ms > ?2))), 0)
         FROM credits_grants g
         WHERE g.holder = ?1 AND (g.expires_ms IS NULL OR g.expires_ms > ?2)
         ORDER BY g.expires_ms IS NULL, g.expires_ms, g.created_ms, g.id",
        (holder, now),
    )?;
    Ok(rows
        .into_iter()
        .filter(|r| r.1 > 0)
        .map(|(id, n)| (id, unsigned(n)))
        .collect())
}
