//! The driver trait: code that talks to a payment method. A provider (config) names one.
use crate::error::PayError;
use crate::money::{Currency, Money};

/// Opaque payment id, minted by the ledger.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PaymentId(pub String);

/// The operations a driver may support.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Authorize,
    Capture,
    Void,
    Refund,
    PartialRefund,
}

/// What a driver can do. Routing and calls check this before acting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Caps {
    pub authorize: bool,
    pub capture: bool,
    pub void: bool,
    pub refund: bool,
    pub partial_refund: bool,
}

impl Caps {
    pub fn supports(&self, op: Op) -> bool {
        match op {
            Op::Authorize => self.authorize,
            Op::Capture => self.capture,
            Op::Void => self.void,
            Op::Refund => self.refund,
            Op::PartialRefund => self.partial_refund,
        }
    }
}

/// A payment driver. Implementations must return a typed error (never `Ok`) for
/// anything they did not actually do.
pub trait Driver: Send + Sync + std::fmt::Debug {
    fn slug(&self) -> &str;
    fn caps(&self) -> Caps;
    fn supports_currency(&self, currency: Currency) -> bool;
    /// Start a payment; returns the new payment id.
    fn authorize(
        &self,
        amount: Money,
        currency: Currency,
        order_ref: &str,
    ) -> Result<PaymentId, PayError>;
    /// Capture `amount` (<= authorized). `operator_ref` is the external proof/reference.
    fn capture(
        &self,
        id: &PaymentId,
        amount: Money,
        currency: Currency,
        operator_ref: &str,
    ) -> Result<(), PayError>;
    fn void(&self, id: &PaymentId) -> Result<(), PayError>;
    /// Refund `amount`; the sum of refunds never exceeds the captured amount.
    fn refund(&self, id: &PaymentId, amount: Money, currency: Currency) -> Result<(), PayError>;
}
