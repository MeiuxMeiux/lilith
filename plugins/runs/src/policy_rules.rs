//! Cancel policy rules (one version's data): cutoff, early/late/no-show outcomes and how
//! long a credit lasts. Stored as JSON per version in `runs_policies` ([`crate::policy`]).

use jiff::{tz::TimeZone, Timestamp, ToSpan};
use lilith_store::Conn;
use serde::{Deserialize, Serialize};

use crate::model::{Error, Result};

/// Outcome choices (same words as the admin UI).
pub const EARLY: [&str; 3] = ["refund_or_credit", "credit", "refund"];
pub const LATE: [&str; 2] = ["credit", "none"];
pub const NO_SHOW: [&str; 2] = ["none", "credit"];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rules {
    pub cutoff_hours: i64,
    pub early: String,
    pub late: String,
    pub no_show: String,
    pub credit_months: i64,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            cutoff_hours: 48,
            early: "refund_or_credit".into(),
            late: "credit".into(),
            no_show: "none".into(),
            credit_months: 12,
        }
    }
}

impl Rules {
    pub(crate) fn check(&self) -> Result<()> {
        let ok = (0..=720).contains(&self.cutoff_hours)
            && (1..=60).contains(&self.credit_months)
            && EARLY.contains(&self.early.as_str())
            && LATE.contains(&self.late.as_str())
            && NO_SHOW.contains(&self.no_show.as_str());
        ok.then_some(())
            .ok_or_else(|| Error::Invalid("policy rules out of range".into()))
    }
}

/// Rules of `version` (defaults if the row is missing or unreadable).
pub(crate) fn rules_for(t: &Conn<'_>, version: i64) -> lilith_store::Result<Rules> {
    let r = t.opt::<(String,)>(
        "SELECT rules FROM runs_policies WHERE version = ?1",
        [version],
    )?;
    Ok(r.and_then(|(j,)| serde_json::from_str(&j).ok())
        .unwrap_or_default())
}

/// `now` plus `months` calendar months (UTC).
pub(crate) fn expiry(now: i64, months: i64) -> i64 {
    let at = Timestamp::from_millisecond(now).unwrap_or(Timestamp::UNIX_EPOCH);
    at.to_zoned(TimeZone::UTC)
        .checked_add(months.months())
        .map_or(now, |z| z.timestamp().as_millisecond())
}
