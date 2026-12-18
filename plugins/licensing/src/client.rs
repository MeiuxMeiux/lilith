//! Client half: what a shipped app runs, offline (W6-04).
//!
//! - [`Activation::check`] verifies lease text with the embedded public key alone, then
//!   binds it to this machine: the lease's `device` must equal one of the local device
//!   ids (it binds to any one network-adapter hash so a new adapter does not lock the
//!   app; the combined id is the fallback). A lease copied from another machine is
//!   [`LeaseError::Device`].
//! - [`Scope`]: the invariant "the local app is free". [`Scope::Local`] features
//!   are open in every state, with or without a lease; only [`Scope::Service`] features
//!   (ones that talk to a hosted service) follow the lease.
//! - Revocation is server-side: a revoked key gets no new lease for any device, so an
//!   existing lease runs out through its grace window and is never renewed.

use ed25519_dalek::VerifyingKey;

use crate::lease::{Lease, LeaseError, Status};
use crate::sign::{parse_public, verify};

/// Who may use a feature.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// Runs on the user's machine: never gated.
    Local,
    /// Calls a hosted service: needs an active or grace lease.
    Service,
}

/// One install: the product's public key, its product name and this machine's ids.
#[derive(Debug, Clone)]
pub struct Activation {
    public: VerifyingKey,
    product: String,
    devices: Vec<String>,
}

/// A lease that verified and binds to this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entitled {
    pub lease: Lease,
    pub status: Status,
}

impl Activation {
    /// `public` is the `ed25519:<hex>` text the app embeds; `devices` are this
    /// machine's ids, most specific first (empty ids are ignored).
    pub fn new(public: &str, product: &str, devices: &[&str]) -> Result<Self, LeaseError> {
        let devices: Vec<String> = devices
            .iter()
            .filter(|d| !d.is_empty())
            .map(|d| d.to_string())
            .collect();
        if devices.is_empty() {
            return Err(LeaseError::Device);
        }
        Ok(Self {
            public: parse_public(public)?,
            product: product.into(),
            devices,
        })
    }

    /// Verify `text` at `now` (unix seconds) and bind it to this machine.
    pub fn check(&self, text: &str, now: i64) -> Result<Entitled, LeaseError> {
        let (lease, status) = verify(&self.public, &self.product, text, now)?;
        if !self.devices.contains(&lease.device) {
            return Err(LeaseError::Device);
        }
        Ok(Entitled { lease, status })
    }

    /// May a feature of `scope` run, given the stored lease text (if any)?
    pub fn allows(&self, scope: Scope, text: Option<&str>, now: i64) -> bool {
        match scope {
            Scope::Local => true,
            Scope::Service => text.is_some_and(|t| self.check(t, now).is_ok()),
        }
    }
}
