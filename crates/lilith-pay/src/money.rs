//! Money is integer cents; a currency is a validated ISO 4217 alpha code.
use crate::error::{codes, PayError};
use std::fmt;

/// An amount in minor units (cents). Never a float.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub struct Money(pub i64);

impl Money {
    pub fn cents(self) -> i64 {
        self.0
    }
    /// A chargeable amount: strictly positive.
    pub fn positive(self) -> Result<Self, PayError> {
        if self.0 > 0 {
            Ok(self)
        } else {
            Err(PayError::new(
                codes::INVALID_AMOUNT,
                "amount must be > 0 cents",
            ))
        }
    }
    pub fn checked_add(self, o: Money) -> Result<Money, PayError> {
        self.0
            .checked_add(o.0)
            .map(Money)
            .ok_or_else(|| PayError::new(codes::INVALID_AMOUNT, "amount overflow"))
    }
}

/// ISO 4217 alphabetic code: exactly three ASCII uppercase letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Currency([u8; 3]);

impl Currency {
    pub fn parse(code: &str) -> Result<Self, PayError> {
        let b = code.as_bytes();
        if b.len() == 3 && b.iter().all(u8::is_ascii_uppercase) {
            Ok(Currency([b[0], b[1], b[2]]))
        } else {
            Err(PayError::new(
                codes::INVALID_CURRENCY,
                "currency must be 3 letters A-Z",
            ))
        }
    }
    pub fn code(&self) -> &str {
        // Only ASCII uppercase bytes are ever stored.
        std::str::from_utf8(&self.0).unwrap_or("XXX")
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}
