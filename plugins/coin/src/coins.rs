//! Coins over a store handle walled to `coin_`. Every change carries an audit event
//! (the host sink appends it in the same transaction); the token appears as a flag only.

use std::sync::Arc;

use lilith_store::{AuditEvent, PluginStore};
use serde_json::{json, Value};

pub use crate::coin::Coin;
use crate::coin::COLS;
use crate::{Error, Result};

/// Milliseconds since the epoch.
pub type Clock = Arc<dyn Fn() -> i64 + Send + Sync>;

fn event(actor: &str, action: &str, target: &str, data: Value) -> Option<AuditEvent> {
    Some(AuditEvent {
        actor: actor.into(),
        action: action.into(),
        target: target.into(),
        data: data.to_string(),
    })
}

/// The coin service.
#[derive(Clone)]
#[allow(missing_debug_implementations)] // holds a clock closure
pub struct Coins {
    store: PluginStore,
    now: Clock,
}

impl Coins {
    pub fn new(store: PluginStore, now: Clock) -> Self {
        Self { store, now }
    }

    pub fn get(&self, slug: &str) -> Result<Coin> {
        let q = format!("SELECT {COLS} FROM coin_coins WHERE slug = ?1");
        self.store
            .read(|c| c.opt::<Coin>(&q, [slug]))?
            .ok_or(Error::Missing)
    }

    /// DS-95: the coin only while shown on the site; hidden reads as missing.
    pub fn shown(&self, slug: &str) -> Result<Coin> {
        self.get(slug)
            .and_then(|c| if c.shown { Ok(c) } else { Err(Error::Missing) })
    }

    pub fn list(&self) -> Result<Vec<Coin>> {
        let q = format!("SELECT {COLS} FROM coin_coins ORDER BY slug");
        Ok(self.store.read(|c| c.all::<Coin>(&q, ()))?)
    }

    /// Add or replace one coin's settings (audited; the token appears as a flag only).
    pub fn put(&self, actor: &str, k: &Coin) -> Result<Coin> {
        k.valid()?;
        let at = (self.now)();
        let sql = format!(
            "INSERT OR REPLACE INTO coin_coins ({COLS}, updated_by, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)"
        );
        self.store.write_audited(|c| {
            c.execute(
                &sql,
                rusqlite::params![
                    k.slug,
                    k.label,
                    k.provider,
                    k.key_id,
                    k.key_slug,
                    k.token,
                    k.front,
                    k.back,
                    k.destination,
                    k.shown,
                    actor,
                    at
                ],
            )?;
            let data = json!({"provider": k.provider, "key_slug": k.key_slug,
                "has_token": k.token.is_some(), "destination": k.destination, "shown": k.shown});
            Ok(((), event(actor, "coin.set", &k.slug, data)))
        })?;
        Ok(k.clone())
    }

    /// Store a provider-confirmed repoint: history row, current destination, one audit
    /// event carrying old and new.
    pub fn record(&self, actor: &str, slug: &str, old: &str, new: &str) -> Result<()> {
        let at = (self.now)();
        Ok(self.store.write_audited(|c| {
            c.execute(
                "INSERT INTO coin_repoints (slug, old, new, actor, at) VALUES (?1, ?2, ?3, ?4, ?5)",
                (slug, old, new, actor, at),
            )?;
            c.execute(
                "UPDATE coin_coins SET destination = ?2, updated_by = ?3, updated_at = ?4 WHERE slug = ?1",
                (slug, new, actor, at),
            )?;
            Ok(((), event(actor, "coin.repoint", slug, json!({"old": old, "new": new}))))
        })?)
    }

    /// Confirmed repoints for one coin, newest first: (old, new, actor, at).
    pub fn history(&self, slug: &str) -> Result<Vec<(String, String, String, i64)>> {
        let q = "SELECT old, new, actor, at FROM coin_repoints WHERE slug = ?1 ORDER BY id DESC";
        Ok(self.store.read(|c| c.all(q, [slug]))?)
    }
}
