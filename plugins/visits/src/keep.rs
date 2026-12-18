//! Keeping and forgetting: the retention setting, the daily sweep, the owner's
//! audited forget. Whole old days go; rows are aggregates only.

use lilith_store::{AuditEvent, Result};

use crate::day;
use crate::tally::{Tally, RETENTION, RETENTION_MAX, RETENTION_MIN};

impl Tally {
    /// The retention setting in days (default [`RETENTION`]).
    pub fn retention(&self) -> Result<i64> {
        let v = self.store.read(|c| {
            c.opt::<(String,)>(
                "SELECT value FROM visits_settings WHERE key = 'retention_days'",
                [],
            )
        })?;
        Ok(v.and_then(|(s,)| s.parse().ok()).unwrap_or(RETENTION))
    }

    /// Set retention (clamped to the bounds), audited as `actor`.
    pub fn set_retention(&self, actor: &str, days: i64) -> Result<i64> {
        let days = days.clamp(RETENTION_MIN, RETENTION_MAX);
        self.store.write_audited(|c| {
            c.execute(
                "INSERT INTO visits_settings (key, value) VALUES ('retention_days', ?1) \
                 ON CONFLICT (key) DO UPDATE SET value = ?1",
                [days.to_string()],
            )?;
            Ok((
                days,
                Some(event(actor, "visits.retention", &days.to_string())),
            ))
        })
    }

    /// Delete every day before `before` (aggregates only), audited. Returns rows gone.
    pub fn forget(&self, actor: &str, before: i64) -> Result<usize> {
        self.store.write_audited(|c| {
            let n = c.execute("DELETE FROM visits_daily WHERE day < ?1", [before])?
                + c.execute("DELETE FROM visits_uniques WHERE day < ?1", [before])?;
            Ok((n, Some(event(actor, "visits.forget", &day::format(before)))))
        })
    }

    /// The retention sweep: days older than the setting go (not audited: it is policy).
    pub fn sweep(&self) -> Result<usize> {
        let before = self.today() - self.retention()?;
        self.store.write(|c| {
            Ok(
                c.execute("DELETE FROM visits_daily WHERE day < ?1", [before])?
                    + c.execute("DELETE FROM visits_uniques WHERE day < ?1", [before])?,
            )
        })
    }
}

fn event(actor: &str, action: &str, target: &str) -> AuditEvent {
    AuditEvent {
        actor: actor.into(),
        action: action.into(),
        target: target.into(),
        data: "{}".into(), // OH-10: audit_log data must be valid JSON
    }
}
