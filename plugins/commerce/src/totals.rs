//! Order totals. Integer cents; the only rounding is `lilith_pricing::round::bps_of`
//! (`cents * bps / 10000`, round half to even), applied per line:
//!
//! 1. line = unit * qty; subtotal = sum of lines.
//! 2. discount: `pct_bps` takes bps_of(line) from each line; `fixed_cents` (capped at
//!    the subtotal) is split across lines in proportion to their amount, floor first,
//!    leftover cents one each to the earliest lines that still have room.
//! 3. tax per line = bps_of(line - line discount, the line's group rate in the region).
//! 4. total = subtotal - discount + tax + shipping (asserted, and a CHECK in the table).

use lilith_pay::Money;
use lilith_pricing::round::{bps_of, BPS_ONE};

use crate::error::{invalid, Result};

/// What a coupon takes off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CouponKind {
    /// Basis points off every line (0..=10000).
    PctBps(u32),
    /// A fixed amount off the order, never more than the subtotal.
    FixedCents(Money),
}

/// One priced line: unit price, quantity and its tax rate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Priced {
    pub unit: Money,
    pub qty: i64,
    pub rate_bps: u32,
}

/// An order's money, frozen at checkout.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Totals {
    pub subtotal: Money,
    pub discount: Money,
    pub tax: Money,
    pub shipping: Money,
    pub total: Money,
}

impl Totals {
    /// subtotal - discount + tax + shipping == total, all non-negative, discount <= subtotal.
    pub fn identity_holds(&self) -> bool {
        let [s, d, t, sh, tot] = [
            self.subtotal,
            self.discount,
            self.tax,
            self.shipping,
            self.total,
        ]
        .map(|m| i128::from(m.cents()));
        s >= 0 && d >= 0 && d <= s && t >= 0 && sh >= 0 && s - d + t + sh == tot
    }
}

fn add(a: i64, b: i64) -> Result<i64> {
    a.checked_add(b)
        .map_or_else(|| invalid("amount overflows"), Ok)
}

/// Totals for `lines` with an optional coupon and a shipping quote.
pub fn compute(lines: &[Priced], coupon: Option<CouponKind>, shipping: Money) -> Result<Totals> {
    if shipping.cents() < 0 {
        return invalid("shipping must be >= 0");
    }
    let mut amounts = Vec::with_capacity(lines.len());
    for l in lines {
        if l.unit.cents() < 0 || l.qty < 1 || l.rate_bps > BPS_ONE {
            return invalid("bad priced line");
        }
        let Some(a) = l.unit.cents().checked_mul(l.qty) else {
            return invalid("line total overflows");
        };
        amounts.push(a);
    }
    let subtotal = amounts.iter().try_fold(0, |s, a| add(s, *a))?;
    let cuts = discounts(&amounts, subtotal, coupon)?;
    let (mut discount, mut tax) = (0, 0);
    for ((a, cut), l) in amounts.iter().zip(&cuts).zip(lines) {
        discount = add(discount, *cut)?;
        tax = add(tax, bps_of(a - cut, l.rate_bps))?;
    }
    let total = add(add(subtotal - discount, tax)?, shipping.cents())?;
    let out = Totals {
        subtotal: Money(subtotal),
        discount: Money(discount),
        tax: Money(tax),
        shipping,
        total: Money(total),
    };
    assert!(out.identity_holds(), "totals identity broken: {out:?}");
    Ok(out)
}

/// Per-line discount; each cut is within 0..=line.
fn discounts(amounts: &[i64], subtotal: i64, coupon: Option<CouponKind>) -> Result<Vec<i64>> {
    match coupon {
        None => Ok(vec![0; amounts.len()]),
        Some(CouponKind::PctBps(bps)) if bps <= BPS_ONE => {
            Ok(amounts.iter().map(|a| bps_of(*a, bps)).collect())
        }
        Some(CouponKind::PctBps(_)) => invalid("coupon over 100%"),
        Some(CouponKind::FixedCents(m)) if m.cents() < 0 => invalid("negative coupon"),
        Some(CouponKind::FixedCents(_)) if subtotal == 0 => Ok(vec![0; amounts.len()]),
        Some(CouponKind::FixedCents(m)) => {
            let off = i128::from(m.cents().min(subtotal));
            let sub = i128::from(subtotal);
            let mut cuts: Vec<i64> = amounts
                .iter()
                .map(|a| i64::try_from(off * i128::from(*a) / sub).unwrap_or(0))
                .collect();
            let mut left = i64::try_from(off).unwrap_or(0) - cuts.iter().sum::<i64>();
            for (cut, a) in cuts.iter_mut().zip(amounts) {
                if left == 0 {
                    break;
                }
                if *cut < *a {
                    *cut += 1;
                    left -= 1;
                }
            }
            Ok(cuts)
        }
    }
}
