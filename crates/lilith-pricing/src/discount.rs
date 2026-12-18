//! Coupons and the client discount policy (types and strict validation).
use crate::error::{codes, PricingError, Result};
use crate::round::BPS_ONE;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Lines in this category never drop below `labour_floor_bps` of their list total.
pub const LABOUR: &str = "labour";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CouponKind {
    /// `value` is basis points off each line's running net.
    PctBps,
    /// `value` is cents off the order, taken from lines in index order.
    FixedCents,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Coupon {
    pub code: String,
    pub kind: CouponKind,
    pub value: i64,
    pub group: String,
}

/// The discount policy for one client.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    /// Coupon catalogue; a request names coupons by code.
    #[serde(default)]
    pub coupons: Vec<Coupon>,
    /// Stacking groups in fixed trim order: applied first to last, trimmed last to first.
    #[serde(default)]
    pub group_order: Vec<String>,
    /// Max total off, in bps of the pre-discount subtotal. `None` = no cap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cap_bps: Option<u32>,
    /// Labour lines keep at least this share of their list total.
    #[serde(default)]
    pub labour_floor_bps: u32,
}

impl Policy {
    pub fn from_json(text: &str) -> Result<Policy> {
        let p: Policy = serde_json::from_str(text)
            .map_err(|e| PricingError::new(codes::DECODE, e.to_string()))?;
        p.validate()?;
        Ok(p)
    }

    pub fn validate(&self) -> Result<()> {
        let bad_bps = |what: &str| PricingError::new(codes::BAD_BPS, what.to_string());
        if self.cap_bps.is_some_and(|c| c > BPS_ONE) {
            return Err(bad_bps("cap_bps"));
        }
        if self.labour_floor_bps > BPS_ONE {
            return Err(bad_bps("labour_floor_bps"));
        }
        let mut groups = BTreeSet::new();
        for g in &self.group_order {
            if !groups.insert(g.as_str()) {
                return Err(PricingError::new(codes::DUPLICATE, format!("group {g:?}")));
            }
        }
        let mut seen = BTreeSet::new();
        for c in &self.coupons {
            if !seen.insert(c.code.as_str()) {
                return Err(PricingError::new(
                    codes::DUPLICATE,
                    format!("coupon {:?}", c.code),
                ));
            }
            if !groups.contains(c.group.as_str()) {
                return Err(PricingError::new(
                    codes::UNKNOWN_GROUP,
                    format!("coupon {} group {:?}", c.code, c.group),
                ));
            }
            match c.kind {
                CouponKind::PctBps if !(0..=i64::from(BPS_ONE)).contains(&c.value) => {
                    return Err(bad_bps(&format!("coupon {}", c.code)));
                }
                CouponKind::FixedCents if c.value < 0 => {
                    return Err(PricingError::new(
                        codes::NEGATIVE,
                        format!("coupon {}", c.code),
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// Resolve requested codes to coupons sorted by group order. Unknown code or two
    /// coupons in one stacking group is an error.
    pub fn resolve(&self, codes_in: &[String]) -> Result<Vec<&Coupon>> {
        let mut picked: Vec<(usize, &Coupon)> = Vec::new();
        for code in codes_in {
            let c = self
                .coupons
                .iter()
                .find(|c| &c.code == code)
                .ok_or_else(|| PricingError::new(codes::UNKNOWN_COUPON, format!("{code:?}")))?;
            let rank = self
                .group_order
                .iter()
                .position(|g| *g == c.group)
                .unwrap_or(usize::MAX);
            if picked.iter().any(|(r, _)| *r == rank) {
                return Err(PricingError::new(
                    codes::GROUP_CONFLICT,
                    format!("two coupons in group {:?}", c.group),
                ));
            }
            picked.push((rank, c));
        }
        picked.sort_by_key(|p| p.0);
        Ok(picked.into_iter().map(|p| p.1).collect())
    }
}
