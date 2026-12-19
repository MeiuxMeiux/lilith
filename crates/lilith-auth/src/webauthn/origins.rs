//! HEARTH-01: more than one address per instance.
//!
//! A passkey binds to one rp id, so moving from `localhost` to a domain would strand the
//! owner. The boot origin stays primary; each extra origin (added by a signed-in, stepped-up
//! owner: the caller gates that) gets its own relying party, and a ceremony runs on the one
//! matching the request's `Origin`. Quick-tunnel hosts change every run and are refused as
//! an rp id. Rows are never deleted (no-wipe).

use std::net::IpAddr;
use std::sync::Arc;

use lilith_store::Store;
use webauthn_rs::prelude::{Url, Webauthn, WebauthnBuilder};

use super::{Config, Error, Passkeys, Result, CHALLENGE_TTL_MS};

/// Parent domains whose names change per run (quick tunnels): never an rp id.
pub const EPHEMERAL: &[&str] = &["trycloudflare.com"];

/// The relying party for one (rp id, origin) pair.
pub(super) fn build(cfg: &Config) -> Result<Webauthn> {
    WebauthnBuilder::new(&cfg.rp_id, &cfg.origin)
        .and_then(|b| {
            b.rp_name(&cfg.rp_name)
                .timeout(std::time::Duration::from_millis(CHALLENGE_TTL_MS as u64))
                .build()
        })
        .map_err(|e| Error::Config(e.to_string()))
}

/// Check an address: `https://<domain>[:port]` or `http://localhost[:port]`, nothing after
/// the host, no IP literal, no quick tunnel. Returns (normalised origin, rp id).
pub fn check_origin(s: &str) -> Result<(String, String)> {
    let u = Url::parse(s.trim()).map_err(|_| Error::BadOrigin)?;
    let host = u.host_str().ok_or(Error::BadOrigin)?.to_ascii_lowercase();
    let local = host == "localhost";
    let scheme = u.scheme() == "https" || (u.scheme() == "http" && local);
    let ip = host.starts_with('[') || host.parse::<IpAddr>().is_ok();
    let extra = !u.username().is_empty() || u.password().is_some() || u.path() != "/";
    let tail = u.query().is_some() || u.fragment().is_some();
    if !scheme || ip || extra || tail || !(local || host.contains('.')) {
        return Err(Error::BadOrigin);
    }
    if EPHEMERAL
        .iter()
        .any(|e| host == *e || host.ends_with(&format!(".{e}")))
    {
        return Err(Error::EphemeralOrigin);
    }
    Ok((u.origin().ascii_serialization(), host))
}

impl Passkeys {
    /// The boot origin (`https://nocturne.test`), no trailing slash.
    pub fn primary(&self) -> String {
        self.cfg.origin.origin().ascii_serialization()
    }

    /// Register `origin` as an extra address (idempotent; the primary is a no-op).
    /// `by` names who added it (a session id). Callers gate who may: owner + step-up.
    pub fn add_origin(&self, store: &Store, origin: &str, by: &str) -> Result<String> {
        let (o, rp_id) = check_origin(origin)?;
        if o == self.primary() {
            return Ok(o);
        }
        self.with(&o, rp_id.clone())?; // the pair must build before it is kept
        let now = self.now();
        store.write(|c| {
            c.execute(
                "INSERT OR IGNORE INTO rp_origins (origin, rp_id, added_by, added_ms)
                 VALUES (?1, ?2, ?3, ?4)",
                (&o, &rp_id, by, now),
            )
        })?;
        Ok(o)
    }

    /// Every address this instance answers passkeys on: the primary first, then by age.
    pub fn origins(&self, store: &Store) -> Result<Vec<String>> {
        let rows: Vec<(String,)> = store.read(|c| {
            c.all(
                "SELECT origin FROM rp_origins ORDER BY added_ms, origin",
                (),
            )
        })?;
        let p = self.primary();
        let rest = rows.into_iter().map(|r| r.0).filter(|o| *o != p);
        Ok(std::iter::once(p.clone()).chain(rest).collect())
    }

    /// The relying party for a request's `Origin`. An added origin gets its own; anything
    /// else (none, the primary, unknown) gets the primary, whose ceremony then fails closed.
    pub fn at(&self, store: &Store, origin: Option<&str>) -> Result<Passkeys> {
        let Some(o) = origin.map(|o| o.trim().trim_end_matches('/').to_ascii_lowercase()) else {
            return Ok(self.clone());
        };
        if o == self.primary() {
            return Ok(self.clone());
        }
        let row: Option<(String,)> = store.read(|c| {
            c.opt(
                "SELECT rp_id FROM rp_origins WHERE origin = ?1",
                [o.as_str()],
            )
        })?;
        match row {
            Some((rp_id,)) => self.with(&o, rp_id),
            None => Ok(self.clone()),
        }
    }

    fn with(&self, origin: &str, rp_id: String) -> Result<Passkeys> {
        let origin = Url::parse(origin).map_err(|_| Error::BadOrigin)?;
        let rp_name = self.cfg.rp_name.clone();
        let cfg = Config {
            rp_id,
            rp_name,
            origin,
        };
        let (wa, clock) = (build(&cfg)?, self.clock.clone());
        Ok(Passkeys {
            wa,
            clock,
            cfg: Arc::new(cfg),
        })
    }
}
