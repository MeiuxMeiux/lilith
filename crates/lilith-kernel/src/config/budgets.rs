//! The `[budgets]` table: spend caps in USD, each defaulting to a $0 cap.

use super::parse::{bad, warn_unknown};
use super::ConfigError;
use toml::{Table, Value};

const BUDGETS: [&str; 4] = ["art_usd", "mail_usd", "ci_usd", "bucket_usd"];

/// Spend caps in USD. Every paid thing defaults to a $0 cap.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Budgets {
    pub art_usd: f64,
    pub mail_usd: f64,
    pub ci_usd: f64,
    pub bucket_usd: f64,
}

fn usd(t: &Table, k: &str) -> Result<f64, ConfigError> {
    let path = format!("budgets.{k}");
    let n = match t.get(k) {
        None => return Ok(0.0),
        Some(Value::Integer(i)) => *i as f64,
        Some(Value::Float(f)) => *f,
        Some(_) => return Err(bad(&path, "a number")),
    };
    let ok = n.is_finite() && n >= 0.0;
    ok.then_some(n).ok_or_else(|| bad(&path, "zero or more"))
}

pub(super) fn budgets(
    t: Option<&Table>,
    warnings: &mut Vec<String>,
) -> Result<Budgets, ConfigError> {
    let Some(t) = t else {
        return Ok(Budgets::default());
    };
    warn_unknown(t, "budgets.", &BUDGETS, warnings);
    Ok(Budgets {
        art_usd: usd(t, "art_usd")?,
        mail_usd: usd(t, "mail_usd")?,
        ci_usd: usd(t, "ci_usd")?,
        bucket_usd: usd(t, "bucket_usd")?,
    })
}
