//! The two built-in drivers: pickup (free; a pickup code the buyer shows) and manual
//! shipping (a flat rate from settings; staff set the tracking text by hand).

use lilith_pay::Money;
use lilith_store::Ulid;

use crate::error::{invalid, CommerceError, Result};
use crate::fulfil::{Fulfilment, Record};
use crate::read::Order;

/// Collect in person. Free; `start` mints a code, `complete` needs it back.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pickup;

impl Pickup {
    pub const SLUG: &'static str = "pickup";
}

impl Fulfilment for Pickup {
    fn slug(&self) -> &'static str {
        Self::SLUG
    }
    fn quote(&self, _: &Order) -> Result<Money> {
        Ok(Money(0))
    }
    fn start(&self, _: &Order) -> Result<String> {
        // The last 8 characters of a ULID are random (Crockford base32).
        let id = Ulid::new().to_string();
        Ok(id[id.len() - 8..].to_owned())
    }
    fn complete(&self, _: &Order, rec: &Record, proof: &str) -> Result<()> {
        match &rec.started {
            Some(code) if code.eq_ignore_ascii_case(proof.trim()) => Ok(()),
            _ => invalid("pickup code does not match"),
        }
    }
}

/// Ship by hand at a flat rate. `flat: None` (no setting) = unconfigured.
#[derive(Debug, Clone, Copy, Default)]
pub struct ShippingManual {
    pub flat: Option<Money>,
}

impl ShippingManual {
    pub const SLUG: &'static str = "shipping_manual";

    /// From the shop setting (cents); `None` leaves the driver unconfigured.
    pub fn new(flat: Option<Money>) -> Self {
        Self { flat }
    }

    fn rate(&self) -> Result<Money> {
        match self.flat {
            Some(m) if m.cents() >= 0 => Ok(m),
            _ => Err(CommerceError::Unconfigured(Self::SLUG.into())),
        }
    }
}

impl Fulfilment for ShippingManual {
    fn slug(&self) -> &'static str {
        Self::SLUG
    }
    fn quote(&self, _: &Order) -> Result<Money> {
        self.rate()
    }
    fn start(&self, _: &Order) -> Result<String> {
        self.rate().map(|_| String::new())
    }
    fn complete(&self, _: &Order, rec: &Record, _: &str) -> Result<()> {
        self.rate()?;
        if rec.tracking.is_none() {
            return invalid("set the tracking text before completing");
        }
        Ok(())
    }
}
