//! Stripe driver (DD-12): Checkout Sessions, signed webhooks, full and partial refunds.
//! Pure like the rest of the crate: a [`Call`] describes one API request (form fields,
//! idempotency key, the vault NAME of the key) and the host's [`Wire`] sends it through
//! lilith-egress with the vault value swapped in at the wire. Keys never pass through
//! here. Test mode is the default and picks `stripe/test/*` names, so a test config can
//! never reach a live key; the driver is OFF (`pay.disabled`) until the host sees the key.
mod driver;
mod form;
mod ops;
mod seen;
mod sig;
mod webhook;

pub use driver::{Item, Session, StripeDriver};
pub use form::encode;
pub use seen::{MemSeen, Seen};
pub use sig::{verify, SigError, Signer, TOLERANCE_SECS};
pub use webhook::{Outcome, Verdict, Webhook};

use crate::error::PayError;

pub const SLUG: &str = "stripe";
/// The egress capability every Stripe call rides.
pub const CAP: &str = "pay:stripe";
/// The only host the capability may reach.
pub const HOSTS: &[&str] = &["api.stripe.com"];
pub const API: &str = "https://api.stripe.com/v1";
/// Provider refused or failed (non-2xx, unreadable reply). Stripe-local code.
pub const PROVIDER: &str = "pay.provider";

/// Driver settings. `enabled` is set by the host only once the secret key is in the vault.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    pub enabled: bool,
    pub test_mode: bool,
    pub success_url: String,
    pub cancel_url: String,
}

impl Config {
    /// OFF and in test mode: the safe default.
    pub fn off(success_url: &str, cancel_url: &str) -> Self {
        Config {
            enabled: false,
            test_mode: true,
            success_url: success_url.to_owned(),
            cancel_url: cancel_url.to_owned(),
        }
    }
    /// Vault name of the API secret key for this mode.
    pub fn key_name(&self) -> &'static str {
        key_name(self.test_mode)
    }
    /// Vault name of the webhook signing secret for this mode.
    pub fn webhook_name(&self) -> &'static str {
        webhook_name(self.test_mode)
    }
}

pub fn key_name(test_mode: bool) -> &'static str {
    if test_mode {
        "stripe/test/secret_key"
    } else {
        "stripe/live/secret_key"
    }
}

pub fn webhook_name(test_mode: bool) -> &'static str {
    if test_mode {
        "stripe/test/webhook_secret"
    } else {
        "stripe/live/webhook_secret"
    }
}

/// One Stripe API request, described as data. Always `POST` with a form body here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Call {
    pub url: String,
    pub form: Vec<(String, String)>,
    /// Sent as `Idempotency-Key`; a retried call is one call at Stripe.
    pub idempotency_key: String,
    /// Vault name of the bearer key; the wire swaps the value in.
    pub key_name: &'static str,
}

/// Sends a [`Call`]; returns (status, body). The host implements it over lilith-egress.
pub trait Wire: Send + Sync + std::fmt::Debug {
    fn send(&self, call: &Call) -> Result<(u16, Vec<u8>), PayError>;
}
