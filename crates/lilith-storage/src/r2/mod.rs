//! S3-compatible (R2) adapter. Every request goes through `lilith-egress` under the
//! bucket's own capabilities (class A = writes, class B = reads; both paid, so the
//! ledger reserves first and the default $0 cap refuses live calls). SigV4 uses a
//! per-day signing key derived inside the vault ([`VaultCredentials`]). There is no
//! list call: the database manifest is the truth.
//!
//! The [`crate::ObjectStore`] impl is blocking (it drives the async calls on its own
//! runtime) and refuses with [`StorageError::Blocking`] inside an async context; async
//! callers use the `*_object` / multipart methods directly.

mod blocking;
mod config;
mod creds;
pub mod errors;
mod large;
mod multipart;
mod object;
mod request;
pub mod sigv4;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_multipart;
#[cfg(test)]
mod tests_sign;

use std::sync::Arc;

use lilith_egress::Egress;

use crate::{OpCounter, Result, StorageError};
pub use config::R2Config;
pub use creds::{Sigv4Source, VaultCredentials};
pub use object::PutOptions;
pub use request::Call;

/// Smallest part S3 accepts (all parts but the last).
pub const MIN_PART: usize = 5 * 1024 * 1024;

/// The adapter. Owns its op counter and a small runtime for the blocking trait impl.
#[derive(Debug)]
pub struct R2Store {
    cfg: R2Config,
    egress: Arc<Egress>,
    creds: Arc<dyn Sigv4Source>,
    ops: OpCounter,
    clock: fn() -> u64,
    rt: tokio::runtime::Runtime,
}

impl R2Store {
    /// Build the adapter; `egress` must have [`R2Config::capabilities`] registered.
    pub fn new(cfg: R2Config, egress: Arc<Egress>, creds: Arc<dyn Sigv4Source>) -> Result<Self> {
        cfg.validate()?;
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        Ok(Self {
            cfg,
            egress,
            creds,
            ops: OpCounter::default(),
            clock: unix_now,
            rt,
        })
    }

    /// Swap the clock (tests pin the SigV4 date).
    pub fn with_clock(mut self, clock: fn() -> u64) -> Self {
        self.clock = clock;
        self
    }

    /// The bucket config.
    pub fn config(&self) -> &R2Config {
        &self.cfg
    }

    fn block<T>(&self, f: impl std::future::Future<Output = Result<T>>) -> Result<T> {
        if tokio::runtime::Handle::try_current().is_ok() {
            return Err(StorageError::Blocking);
        }
        self.rt.block_on(f)
    }
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
