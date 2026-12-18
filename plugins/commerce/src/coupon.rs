//! Coupons: stored by code hash only (codes are trimmed and upper-cased first). A
//! redemption is an append-only row written inside the checkout transaction, and the
//! use counts are read in that same `BEGIN IMMEDIATE`, so two concurrent checkouts can
//! never pass `max_uses`. Unknown, not started, ended, below the minimum or used up all
//! refuse with the one neutral [`CommerceError::CouponInvalid`].

use lilith_pay::Money;
use lilith_store::{Conn, Ulid};

use crate::atomic::hash;
use crate::error::{invalid, CommerceError, Result, Tx};
use crate::model::Commerce;
use crate::totals::CouponKind;

/// A coupon's rules. `None` limits are unlimited.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CouponSpec {
    pub kind: CouponKind,
    pub min_subtotal: Money,
    pub starts_ms: u64,
    pub ends_ms: Option<u64>,
    pub max_uses: Option<u32>,
    pub per_member_uses: Option<u32>,
}

fn code_hash(code: &str) -> Result<String> {
    let c = code.trim().to_ascii_uppercase();
    if c.is_empty() || c.len() > 64 {
        return invalid("coupon code must be 1..=64 bytes");
    }
    Ok(hash(&c))
}

impl Commerce {
    /// Store a coupon. The code itself is never stored.
    pub fn add_coupon(&self, code: &str, s: &CouponSpec) -> Result<Ulid> {
        let h = code_hash(code)?;
        let (kind, amount) = match s.kind {
            CouponKind::PctBps(b) if b <= 10_000 => ("pct_bps", i64::from(b)),
            CouponKind::FixedCents(m) if m.cents() >= 0 => ("fixed_cents", m.cents()),
            _ => return invalid("coupon amount out of range"),
        };
        let zero = |n: Option<u32>| n == Some(0);
        if s.min_subtotal.cents() < 0 || zero(s.max_uses) || zero(s.per_member_uses) {
            return invalid("coupon limits must be positive");
        }
        let starts = crate::error::ms(s.starts_ms)?;
        let ends = s.ends_ms.map(crate::error::ms).transpose()?;
        if ends.is_some_and(|e| e <= starts) {
            return invalid("coupon ends before it starts");
        }
        let now = self.now()?;
        let id = Ulid::new();
        self.store.write(|t| {
            let taken =
                t.opt::<(String,)>("SELECT id FROM commerce_coupons WHERE code_hash = ?1", [&h])?;
            if taken.is_some() {
                return Ok(Err(CommerceError::Duplicate("coupon code".into())));
            }
            t.execute(
                "INSERT INTO commerce_coupons (id, code_hash, kind, amount, min_subtotal,
                 starts_ms, ends_ms, max_uses, per_member_uses, created_ms)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                rusqlite::params![
                    id,
                    h,
                    kind,
                    amount,
                    s.min_subtotal.cents(),
                    starts,
                    ends,
                    s.max_uses,
                    s.per_member_uses,
                    now
                ],
            )?;
            Ok(Ok(id))
        })?
    }

    /// How many times a coupon has been redeemed.
    pub fn coupon_uses(&self, coupon: Ulid) -> Result<i64> {
        let sql = "SELECT COUNT(*) FROM commerce_coupon_redemptions WHERE coupon_id = ?1";
        Ok(self.store.read(|t| t.one::<(i64,)>(sql, [coupon]))?.0)
    }
}

type Row = (Ulid, String, i64, i64);

/// The coupon `code` if `owner` may redeem it now on `subtotal`; else the neutral refusal.
pub(crate) fn redeemable(
    t: &Conn<'_>,
    code: &str,
    owner: &str,
    subtotal: i64,
    now: i64,
) -> Tx<(Ulid, CouponKind)> {
    let Ok(h) = code_hash(code) else {
        return Ok(Err(CommerceError::CouponInvalid));
    };
    let Some((id, kind, amount, min)) = t.opt::<Row>(
        "SELECT id, kind, amount, min_subtotal FROM commerce_coupons WHERE code_hash = ?1
         AND starts_ms <= ?2 AND (ends_ms IS NULL OR ends_ms > ?2)",
        (&h, now),
    )?
    else {
        return Ok(Err(CommerceError::CouponInvalid));
    };
    let (max, per) = t.one::<(Option<i64>, Option<i64>)>(
        "SELECT max_uses, per_member_uses FROM commerce_coupons WHERE id = ?1",
        [id],
    )?;
    let (all, mine) = t.one::<(i64, i64)>(
        "SELECT COUNT(*), COALESCE(SUM(owner = ?2), 0) FROM commerce_coupon_redemptions
         WHERE coupon_id = ?1",
        (id, owner),
    )?;
    let used_up = max.is_some_and(|m| all >= m) || per.is_some_and(|p| mine >= p);
    if subtotal < min || used_up {
        return Ok(Err(CommerceError::CouponInvalid));
    }
    let kind = if kind == "pct_bps" {
        CouponKind::PctBps(u32::try_from(amount).unwrap_or(u32::MAX))
    } else {
        CouponKind::FixedCents(Money(amount))
    };
    Ok(Ok((id, kind)))
}
