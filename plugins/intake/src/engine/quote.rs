//! Quotes (BK-03): integer cents, no floats. Charter = whole hours rounded up, never below
//! the minimum, times the hourly rate; gratuity is a share of the subtotal; a deposit is a
//! share of the total, due now only when on (optional: the customer may skip it).

use serde::Serialize;

use super::mode::Deposit;
use super::rules::Rules;
use super::{EngineError, Result};

const HOUR_MS: i64 = 3_600_000;

/// A priced booking, as shown before anyone pays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Quote {
    /// Hours, nights or people billed (after any minimum).
    pub units: i64,
    pub subtotal_cents: i64,
    pub gratuity_cents: i64,
    pub total_cents: i64,
    pub deposit: Deposit,
    /// Asked now: 0 when the deposit is off.
    pub deposit_cents: i64,
    /// Left after the deposit.
    pub balance_cents: i64,
}

/// `cents * bp / 10_000`, rounded half up.
pub fn share(cents: i64, bp: u32) -> i64 {
    (cents * i64::from(bp) + 5_000) / 10_000
}

/// Price `units` at `rate` under the rules' gratuity and deposit.
pub fn finish(r: &Rules, units: i64, rate_cents: i64) -> Result<Quote> {
    let subtotal = units
        .checked_mul(rate_cents)
        .ok_or_else(|| EngineError::Invalid("quote overflows".into()))?;
    let gratuity = share(subtotal, r.gratuity_bp.unwrap_or(0));
    let total = subtotal + gratuity;
    let deposit = r.deposit.unwrap_or_default();
    let deposit_cents = match deposit {
        Deposit::Off => 0,
        _ => share(total, r.deposit_bp.unwrap_or(0)),
    };
    Ok(Quote {
        units,
        subtotal_cents: subtotal,
        gratuity_cents: gratuity,
        total_cents: total,
        deposit,
        deposit_cents,
        balance_cents: total - deposit_cents,
    })
}

/// Billed hours of a span: whole hours rounded up, at least the minimum.
pub fn billed_hours(r: &Rules, start_ms: i64, end_ms: i64) -> Result<i64> {
    if end_ms <= start_ms {
        return Err(EngineError::Invalid("end must be after start".into()));
    }
    let hours = (end_ms - start_ms + HOUR_MS - 1) / HOUR_MS;
    Ok(hours.max(i64::from(r.min_hours.unwrap_or(0))))
}

/// A whole-vehicle charter: party within capacity, billed hours times the hourly rate.
pub fn charter(r: &Rules, start_ms: i64, end_ms: i64, party: u32) -> Result<Quote> {
    let cap = r.capacity.unwrap_or(u32::MAX);
    if party == 0 || party > cap {
        return Err(EngineError::Invalid(format!(
            "party of {party}: 1 to {cap}"
        )));
    }
    let rate = r
        .rate_cents_per_hour
        .ok_or_else(|| EngineError::Invalid("no hourly rate".into()))?;
    finish(r, billed_hours(r, start_ms, end_ms)?, rate)
}
