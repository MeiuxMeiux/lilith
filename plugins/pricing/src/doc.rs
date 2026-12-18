//! The stored document: one price book, its client policy (coupon catalogue) and coupon
//! expiries, decoded strictly through lilith-pricing. Only the book is ever published;
//! the policy and expiries stay server-side so coupon codes are never listed.

use std::collections::BTreeMap;

use lilith_pricing::lines::MAX_LINES;
use lilith_pricing::{codes, quote, Policy, PriceBook, PricingError, Quote, QuoteRequest};
use serde::{Deserialize, Serialize};

/// The neutral code for any coupon that cannot be used: unknown, expired, or clashing
/// with another valid code. One answer for all, so probing reveals nothing.
pub const COUPON_INVALID: &str = "coupon.invalid";

/// Book + policy + per-code expiry (unix ms; a code past its time is unusable).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Doc {
    pub book: PriceBook,
    #[serde(default = "no_policy")]
    pub policy: Policy,
    #[serde(default)]
    pub expires: BTreeMap<String, i64>,
}

fn no_policy() -> Policy {
    Policy {
        coupons: Vec::new(),
        group_order: Vec::new(),
        cap_bps: None,
        labour_floor_bps: 0,
    }
}

/// A public quote failure: a stable code only (no detail echoing the catalogue).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Refused(pub &'static str);

impl Doc {
    /// Strict decode and validation; every failure carries a `pricing.*` code.
    pub fn from_json(text: &str) -> Result<Doc, PricingError> {
        let d: Doc = serde_json::from_str(text)
            .map_err(|e| PricingError::new(codes::DECODE, e.to_string()))?;
        d.book.validate()?;
        d.policy.validate()?;
        if let Some(c) = d.expires.keys().find(|c| !d.has_coupon(c)) {
            let detail = format!("expiry for {c:?}");
            return Err(PricingError::new(codes::UNKNOWN_COUPON, detail));
        }
        Ok(d)
    }

    fn has_coupon(&self, code: &str) -> bool {
        self.policy.coupons.iter().any(|c| c.code == code)
    }

    /// Is `code` usable at `now_ms` (exists and not expired)?
    fn live(&self, code: &str, now_ms: i64) -> bool {
        self.has_coupon(code) && self.expires.get(code).is_none_or(|t| now_ms < *t)
    }

    /// Quote a raw request body. Coupon trouble of any kind is [`COUPON_INVALID`].
    pub fn quote_json(&self, body: &[u8], now_ms: i64) -> Result<Quote, Refused> {
        let text = std::str::from_utf8(body).map_err(|_| Refused(codes::DECODE))?;
        let req = QuoteRequest::from_json(text).map_err(|e| Refused(e.code))?;
        if req.lines.len() > MAX_LINES {
            return Err(Refused(codes::TOO_MANY_LINES));
        }
        if req.coupons.iter().any(|c| !self.live(c, now_ms)) {
            return Err(Refused(COUPON_INVALID));
        }
        quote(&self.book, &req, &self.policy).map_err(|e| match e.code {
            codes::UNKNOWN_COUPON | codes::GROUP_CONFLICT => Refused(COUPON_INVALID),
            c => Refused(c),
        })
    }
}
