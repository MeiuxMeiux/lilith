//! Google Cloud Storage adapter over the XML API with an HMAC interoperability key
//! (access id + secret, entered in the admin GUI into the vault). GCS speaks the S3
//! dialect there, so this wraps the shared S3 engine ([`R2Store`]): SigV4 with region
//! `auto` on `storage.googleapis.com`, per-day signing key derived inside the vault,
//! XML multipart for large uploads, SigV4 query-signed GET URLs (ttl capped at 7 days).
//! No service-account JSON / RS256 here. Calls go through `lilith-egress` under the
//! paid caps `storage.<bucket>.{a,b}`; there is no list call.

mod config;
pub mod errors;
mod store;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_multipart;
#[cfg(test)]
mod tests_sign;

use std::sync::Arc;

use lilith_egress::Egress;

use crate::r2::{R2Store, Sigv4Source};
use crate::Result;
pub use config::{GcsConfig, GCS_HOST};

/// The adapter: the S3 engine pointed at GCS, with GCS wording on credential errors.
#[derive(Debug)]
pub struct GcsStore {
    cfg: GcsConfig,
    engine: R2Store,
}

impl GcsStore {
    /// Build the adapter; `egress` must have [`GcsConfig::capabilities`] registered.
    /// `creds` carries the HMAC access id and the vault-held HMAC secret.
    pub fn new(cfg: GcsConfig, egress: Arc<Egress>, creds: Arc<dyn Sigv4Source>) -> Result<Self> {
        let engine = R2Store::new(cfg.engine(), egress, creds)?;
        Ok(Self { cfg, engine })
    }

    /// Swap the clock (tests pin the SigV4 date).
    pub fn with_clock(mut self, clock: fn() -> u64) -> Self {
        self.engine = self.engine.with_clock(clock);
        self
    }

    /// The bucket config.
    pub fn config(&self) -> &GcsConfig {
        &self.cfg
    }

    /// The underlying S3 engine (request signing, multipart primitives).
    pub fn engine(&self) -> &R2Store {
        &self.engine
    }
}
