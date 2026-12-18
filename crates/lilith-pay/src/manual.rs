//! The manual driver: an operator takes payment offline (bank transfer, cash, cheque)
//! and records it. Authorize opens a pending record; capture marks it paid by an
//! operator reference; void and refund are recorded. All state goes through `Payment`.
use crate::driver::{Caps, Driver, PaymentId};
use crate::error::PayError;
use crate::ledger::Ledger;
use crate::money::{Currency, Money};
use crate::status::{Payment, Status};
use std::sync::Arc;

pub const SLUG: &str = "manual";

#[derive(Debug)]
pub struct ManualDriver {
    ledger: Arc<dyn Ledger>,
    currencies: Vec<Currency>,
}

impl ManualDriver {
    /// A manual driver accepting the given currencies, recording into `ledger`.
    pub fn new(ledger: Arc<dyn Ledger>, currencies: Vec<Currency>) -> Self {
        ManualDriver { ledger, currencies }
    }
    /// Read a record (for operators and tests).
    pub fn payment(&self, id: &PaymentId) -> Result<Payment, PayError> {
        self.ledger.get(id)
    }
    fn apply(
        &self,
        id: &PaymentId,
        f: impl FnOnce(&mut Payment) -> Result<(), PayError>,
    ) -> Result<(), PayError> {
        let mut p = self.ledger.get(id)?;
        f(&mut p)?;
        self.ledger.update(p)
    }
}

impl Driver for ManualDriver {
    fn slug(&self) -> &str {
        SLUG
    }
    fn caps(&self) -> Caps {
        Caps {
            authorize: true,
            capture: true,
            void: true,
            refund: true,
            partial_refund: true,
        }
    }
    fn supports_currency(&self, currency: Currency) -> bool {
        self.currencies.contains(&currency)
    }
    fn authorize(
        &self,
        amount: Money,
        currency: Currency,
        order_ref: &str,
    ) -> Result<PaymentId, PayError> {
        if !self.supports_currency(currency) {
            let msg = format!("manual does not take {currency}");
            return Err(PayError::new(crate::codes::UNSUPPORTED, msg));
        }
        let id = self.ledger.next_id(SLUG)?;
        let p = Payment::pending(id.clone(), amount, currency, order_ref)?;
        self.ledger.insert(p)?;
        Ok(id)
    }
    /// Operator confirms the money arrived: pending -> authorized -> captured, each step
    /// through the one writer. `apply` works on a copy and stores it only on success,
    /// so a refused capture leaves the record pending.
    fn capture(
        &self,
        id: &PaymentId,
        amount: Money,
        currency: Currency,
        operator_ref: &str,
    ) -> Result<(), PayError> {
        self.apply(id, |p| {
            if p.status() == Status::Pending {
                p.authorize()?;
            }
            p.capture(amount, currency, operator_ref)
        })
    }
    fn void(&self, id: &PaymentId) -> Result<(), PayError> {
        self.apply(id, Payment::void)
    }
    fn refund(&self, id: &PaymentId, amount: Money, currency: Currency) -> Result<(), PayError> {
        self.apply(id, |p| p.refund(amount, currency))
    }
}
