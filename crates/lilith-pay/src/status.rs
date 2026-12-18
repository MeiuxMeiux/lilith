//! Payment status has exactly one writer: the methods on `Payment` below. Fields are
//! private; every change goes through `step`, which refuses illegal transitions.
use crate::driver::PaymentId;
use crate::error::{codes, PayError};
use crate::money::{Currency, Money};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Pending,
    Authorized,
    Captured,
    PartiallyRefunded,
    Refunded,
    Voided,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Pending => "pending",
            Status::Authorized => "authorized",
            Status::Captured => "captured",
            Status::PartiallyRefunded => "partially_refunded",
            Status::Refunded => "refunded",
            Status::Voided => "voided",
        }
    }
    /// The whole transition table. Anything not listed is `pay.illegal`.
    pub fn can_go(self, to: Status) -> bool {
        use Status::*;
        matches!(
            (self, to),
            (Pending, Authorized)
                | (Authorized, Captured)
                | (Captured, Refunded)
                | (Captured, PartiallyRefunded)
                | (PartiallyRefunded, PartiallyRefunded)
                | (PartiallyRefunded, Refunded)
                | (Pending, Voided)
                | (Authorized, Voided)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payment {
    id: PaymentId,
    currency: Currency,
    authorized: Money,
    captured: Money,
    refunded: Money,
    status: Status,
    order_ref: String,
    operator_ref: Option<String>,
}

impl Payment {
    /// A new pending payment. The amount must be positive.
    pub fn pending(
        id: PaymentId,
        amount: Money,
        currency: Currency,
        order_ref: &str,
    ) -> Result<Self, PayError> {
        Ok(Payment {
            id,
            currency,
            authorized: amount.positive()?,
            captured: Money(0),
            refunded: Money(0),
            status: Status::Pending,
            order_ref: order_ref.to_owned(),
            operator_ref: None,
        })
    }
    fn legal(&self, to: Status) -> Result<(), PayError> {
        if self.status.can_go(to) {
            return Ok(());
        }
        let msg = format!("{} -> {}", self.status.as_str(), to.as_str());
        Err(PayError::new(codes::ILLEGAL, msg))
    }
    fn step(&mut self, to: Status) -> Result<(), PayError> {
        self.legal(to)?;
        self.status = to;
        Ok(())
    }
    fn same_currency(&self, c: Currency) -> Result<(), PayError> {
        if c == self.currency {
            return Ok(());
        }
        let msg = format!("payment is {}, got {}", self.currency, c);
        Err(PayError::new(codes::CURRENCY_MISMATCH, msg))
    }

    pub fn authorize(&mut self) -> Result<(), PayError> {
        self.step(Status::Authorized)
    }
    pub fn capture(&mut self, amount: Money, c: Currency, op_ref: &str) -> Result<(), PayError> {
        self.legal(Status::Captured)?;
        self.same_currency(c)?;
        let amount = amount.positive()?;
        if amount > self.authorized {
            return Err(PayError::new(
                codes::OVER_CAPTURE,
                "capture exceeds authorized",
            ));
        }
        self.step(Status::Captured)?;
        self.captured = amount;
        self.operator_ref = Some(op_ref.to_owned());
        Ok(())
    }
    pub fn void(&mut self) -> Result<(), PayError> {
        self.step(Status::Voided)
    }
    /// Refund part or all of what was captured; partial refunds sum.
    pub fn refund(&mut self, amount: Money, c: Currency) -> Result<(), PayError> {
        self.legal(Status::PartiallyRefunded)?;
        self.same_currency(c)?;
        let amount = amount.positive()?;
        let total = self.refunded.checked_add(amount)?;
        if total > self.captured {
            return Err(PayError::new(codes::OVER_REFUND, "refunds exceed captured"));
        }
        let to = if total == self.captured {
            Status::Refunded
        } else {
            Status::PartiallyRefunded
        };
        self.step(to)?;
        self.refunded = total;
        Ok(())
    }
}

#[rustfmt::skip] // one-line read-only getters
impl Payment {
    pub fn id(&self) -> &PaymentId { &self.id }
    pub fn status(&self) -> Status { self.status }
    pub fn currency(&self) -> Currency { self.currency }
    pub fn authorized(&self) -> Money { self.authorized }
    pub fn captured(&self) -> Money { self.captured }
    pub fn refunded(&self) -> Money { self.refunded }
    pub fn order_ref(&self) -> &str { &self.order_ref }
    pub fn operator_ref(&self) -> Option<&str> { self.operator_ref.as_deref() }
}
