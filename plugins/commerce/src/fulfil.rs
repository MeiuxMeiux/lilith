//! Fulfilment drivers. A driver quotes shipping at checkout, then staff start and
//! complete the order through it; the order machine moves only through its existing
//! `fulfil` and `complete` transitions. A driver that is missing from [`Drivers`] or
//! lacks its settings refuses with [`CommerceError::Unconfigured`]: it never fakes.

use std::collections::BTreeMap;
use std::sync::Arc;

use lilith_pay::Money;

use crate::error::{CommerceError, Result};
use crate::read::Order;

/// What has been recorded for an order's fulfilment so far.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    /// The driver chosen at checkout.
    pub driver: String,
    /// The detail `start` returned (e.g. a pickup code), once started.
    pub started: Option<String>,
    /// The newest tracking text staff set, if any.
    pub tracking: Option<String>,
}

/// One way to get goods to a buyer.
pub trait Fulfilment: Send + Sync {
    /// Stable id stored with the order.
    fn slug(&self) -> &'static str;
    /// Shipping for this order, in cents.
    fn quote(&self, order: &Order) -> Result<Money>;
    /// Begin fulfilment; the returned detail is recorded (and shown to staff).
    fn start(&self, order: &Order) -> Result<String>;
    /// Whether the order may complete now. `proof` is what staff entered.
    fn complete(&self, order: &Order, rec: &Record, proof: &str) -> Result<()>;
}

/// The drivers a shop has configured, by slug.
#[derive(Clone, Default)]
pub struct Drivers {
    map: BTreeMap<&'static str, Arc<dyn Fulfilment>>,
}

impl std::fmt::Debug for Drivers {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.map.keys()).finish()
    }
}

impl Drivers {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add (or replace) a driver.
    #[must_use]
    pub fn with(mut self, d: Arc<dyn Fulfilment>) -> Self {
        self.map.insert(d.slug(), d);
        self
    }

    /// The driver for `slug`, or `Unconfigured`.
    pub fn get(&self, slug: &str) -> Result<&dyn Fulfilment> {
        self.map
            .get(slug)
            .map(|d| d.as_ref())
            .ok_or_else(|| CommerceError::Unconfigured(slug.to_owned()))
    }
}
