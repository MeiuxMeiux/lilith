//! The switch and the preview links over a store handle walled to `curtain_`. Every
//! change returns its audit event (the host sink appends it in the same transaction).
//! Tokens leave only once, at mint; only their SHA-256 hex is stored.

use std::sync::Arc;

use lilith_store::PluginStore;
use serde::Serialize;

use crate::gate::is_slug;
use crate::links::{digest, event, random_hex, Link};
use crate::{Error, Result};

/// Milliseconds since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;
/// The teaser page slug when none was ever set.
pub const DEFAULT_TEASER: &str = "coming-soon";
/// Preview link lifetimes: one hour to ninety days.
pub const MIN_TTL_MS: i64 = 3_600_000;
pub const MAX_TTL_MS: i64 = 90 * 86_400_000;
/// First path segments a teaser slug may not take (they never render a page).
const RESERVED: &[&str] = &[
    "admin", "p", "assets", "skin", "fonts", "vendor", "health", "healthz", "version",
];

/// The current switch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct State {
    pub on: bool,
    pub teaser: String,
}

/// The curtain service.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds a clock closure
pub struct Curtain {
    pub(crate) store: PluginStore,
    pub(crate) now: Clock,
}

impl Curtain {
    pub fn new(store: PluginStore, now: Clock) -> Self {
        Self { store, now }
    }

    /// The newest switch row; none means off with the default teaser.
    pub fn state(&self) -> Result<State> {
        let q = "SELECT is_on, teaser FROM curtain_switch ORDER BY id DESC LIMIT 1";
        let row = self.store.read(|c| c.opt::<(i64, String)>(q, ()))?;
        Ok(row.map_or_else(
            || State {
                on: false,
                teaser: DEFAULT_TEASER.into(),
            },
            |(on, teaser)| State {
                on: on == 1,
                teaser,
            },
        ))
    }

    /// Raise or lower the curtain (teaser `None` keeps the current one); audited.
    pub fn set(&self, actor: &str, on: bool, teaser: Option<&str>) -> Result<State> {
        let teaser = match teaser {
            Some(t) if !is_slug(t) || RESERVED.contains(&t) => {
                return Err(Error::Bad("teaser slug"))
            }
            Some(t) => t.to_string(),
            None => self.state()?.teaser,
        };
        let at = (self.now)();
        let action = if on { "curtain.on" } else { "curtain.off" };
        self.store.write_audited(|c| {
            c.execute(
                "INSERT INTO curtain_switch (is_on, teaser, actor, at) VALUES (?1, ?2, ?3, ?4)",
                (i64::from(on), teaser.as_str(), actor, at),
            )?;
            Ok((
                (),
                event(
                    actor,
                    action,
                    "curtain",
                    serde_json::json!({ "teaser": teaser }),
                ),
            ))
        })?;
        Ok(State { on, teaser })
    }

    /// A new preview link good for `ttl_ms` (clamped); returns it and its token, once.
    pub fn mint(&self, actor: &str, label: &str, ttl_ms: i64) -> Result<(Link, String)> {
        let label: String = label
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(80)
            .collect();
        let (id, token) = (random_hex(8)?, random_hex(32)?);
        let now = (self.now)();
        let expires_at = now + ttl_ms.clamp(MIN_TTL_MS, MAX_TTL_MS);
        let data = serde_json::json!({ "label": label, "expires_at": expires_at });
        self.store.write_audited(|c| {
            c.execute(
                "INSERT INTO curtain_links (id, token_hash, label, created_by, created_at, expires_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                (id.as_str(), digest(&token), label.as_str(), actor, now, expires_at),
            )?;
            Ok(((), event(actor, "curtain.link.mint", &id, data)))
        })?;
        let link = Link {
            id,
            label,
            created_at: now,
            expires_at,
            revoked_at: None,
            last_used_at: None,
            uses: 0,
        };
        Ok((link, token))
    }

    /// Revoke link `id` (already revoked or unknown = `false`); audited.
    pub fn revoke(&self, actor: &str, id: &str) -> Result<bool> {
        let at = (self.now)();
        Ok(self.store.write_audited(|c| {
            let n = c.execute(
                "UPDATE curtain_links SET revoked_at = ?1 WHERE id = ?2 AND revoked_at IS NULL",
                (at, id),
            )?;
            Ok((
                n == 1,
                (n == 1)
                    .then(|| event(actor, "curtain.link.revoke", id, serde_json::json!({})))
                    .flatten(),
            ))
        })?)
    }
}
