//! Category restriction: denied regions and a minimum verified age.
use super::{codes, Blocker, Cart};

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Restriction {
    pub category: String,
    /// Region codes (compared ASCII case-insensitively) where the category is not sold.
    pub regions_denied: Vec<String>,
    /// Minimum proven age; None = no age check.
    pub min_age: Option<u8>,
}

impl Restriction {
    pub(super) fn check(&self, cart: &Cart, out: &mut Vec<Blocker>) {
        let buyer = &cart.buyer;
        let denied = self
            .regions_denied
            .iter()
            .any(|r| r.eq_ignore_ascii_case(&buyer.region));
        let young = match self.min_age {
            Some(min) => buyer.age_verified.is_none_or(|a| a < min),
            None => false,
        };
        for (i, line) in cart.lines.iter().enumerate() {
            if line.category != self.category {
                continue;
            }
            if denied {
                out.push(Blocker {
                    code: codes::REGION,
                    line: Some(i),
                });
            }
            if young {
                out.push(Blocker {
                    code: codes::AGE,
                    line: Some(i),
                });
            }
        }
    }
}
