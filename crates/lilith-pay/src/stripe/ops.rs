//! [`Driver`] for [`StripeDriver`]: authorize is a one-line checkout, capture and void
//! belong to the webhook, refund records only what Stripe accepted.
use super::driver::{err, Item, StripeDriver};
use super::{form, PROVIDER, SLUG};
use crate::driver::{Caps, Driver, PaymentId};
use crate::error::{codes, PayError};
use crate::money::{Currency, Money};

impl Driver for StripeDriver {
    fn slug(&self) -> &str {
        SLUG
    }
    fn caps(&self) -> Caps {
        Caps {
            authorize: true,
            capture: false,
            void: false,
            refund: true,
            partial_refund: true,
        }
    }
    fn supports_currency(&self, currency: Currency) -> bool {
        self.currencies.contains(&currency)
    }
    /// One-line checkout for `amount`; read the hosted page back with `session`.
    fn authorize(
        &self,
        amount: Money,
        currency: Currency,
        order_ref: &str,
    ) -> Result<PaymentId, PayError> {
        let it = Item {
            name: order_ref.to_owned(),
            unit: amount,
            qty: 1,
        };
        Ok(self.checkout(&[it], currency, order_ref)?.payment)
    }
    fn capture(&self, _: &PaymentId, _: Money, _: Currency, _: &str) -> Result<(), PayError> {
        Err(err(
            codes::UNSUPPORTED,
            "stripe captures through the signed webhook",
        ))
    }
    fn void(&self, _: &PaymentId) -> Result<(), PayError> {
        Err(err(
            codes::UNSUPPORTED,
            "stripe sessions expire; the webhook voids them",
        ))
    }
    fn refund(&self, id: &PaymentId, amount: Money, currency: Currency) -> Result<(), PayError> {
        self.on()?;
        let mut p = self.ledger.get(id)?;
        p.clone().refund(amount, currency)?; // refuse locally before any call
        let intent = p
            .operator_ref()
            .ok_or_else(|| err(codes::ILLEGAL, "no payment intent"))?;
        let key = format!(
            "refund-{}-{}-{}",
            id.0,
            p.refunded().cents(),
            amount.cents()
        );
        let v = self.call("/refunds", form::refund(intent, amount, id), key)?;
        if !matches!(v["status"].as_str(), Some("succeeded" | "pending")) {
            return Err(err(PROVIDER, "refund not accepted"));
        }
        p.refund(amount, currency)?;
        self.ledger.update(p)
    }
}
