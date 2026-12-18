//! lilith-heimdall (card W8-02): the watcher every Lilith daemon reports to.
//!
//! - [`beat`]: a roster of expected beaters, the beats received, and [`beat::assess`]:
//!   stale, never seen, failing checks, and **unknown beaters** (a box nobody listed is
//!   reported, never silently accepted).
//! - [`backup_alarm`]: Noah's "no good backup in N hours" (a site went 12 days without
//!   a backup on 10-22..11-03 because the timer stayed on the old box).
//! - [`renew`]: renewals are ON by default for every box and domain (a box lapsed for
//!   non-payment on 10-21); turning one off is explicit and named.
//!
//! Everything takes `now_ms` from the caller, so tests run on a fake clock.

pub mod beat;
pub mod renew;

/// Hours without a good backup before Noah raises the alarm, unless configured.
pub const DEFAULT_BACKUP_MAX_HOURS: u64 = 30;
const HOUR_MS: u64 = 3_600_000;

/// Something the owner should hear about. Text names hosts and ages, never secrets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Finding {
    /// A listed beater has not beaten within its window.
    Stale { host: String, age_ms: u64 },
    /// A listed beater has never beaten.
    Never { host: String },
    /// A beat arrived from a host that is not on the roster.
    Unknown { host: String },
    /// A beat reported a failing check.
    Failing { host: String, check: String },
    /// No good (uploaded and, when drills run, verified) backup within the limit.
    NoGoodBackup { age_ms: Option<u64>, max_hours: u64 },
    /// A box or domain renewal is due within its reminder window.
    RenewalDue { name: String, days_left: i64 },
}

impl Finding {
    /// One line for an alert or a report.
    pub fn line(&self) -> String {
        match self {
            Finding::Stale { host, age_ms } => {
                format!("{host}: no heartbeat for {} h", age_ms / HOUR_MS)
            }
            Finding::Never { host } => format!("{host}: listed but never sent a heartbeat"),
            Finding::Unknown { host } => format!("{host}: heartbeat from a host not on the roster"),
            Finding::Failing { host, check } => format!("{host}: check {check} failing"),
            Finding::NoGoodBackup {
                age_ms: None,
                max_hours,
            } => {
                format!("no good backup yet (limit {max_hours} h)")
            }
            Finding::NoGoodBackup {
                age_ms: Some(a),
                max_hours,
            } => format!(
                "last good backup {} h ago (limit {max_hours} h)",
                a / HOUR_MS
            ),
            Finding::RenewalDue { name, days_left } => {
                format!("{name}: renewal due in {days_left} day(s)")
            }
        }
    }
}

/// Noah's alarm: `last_good_age_ms` is the age of the newest good backup (`None` when
/// there has never been one). Raises when there is none or it is older than `max_hours`
/// (0 means [`DEFAULT_BACKUP_MAX_HOURS`]).
pub fn backup_alarm(last_good_age_ms: Option<u64>, max_hours: u64) -> Option<Finding> {
    let max_hours = if max_hours == 0 {
        DEFAULT_BACKUP_MAX_HOURS
    } else {
        max_hours
    };
    match last_good_age_ms {
        Some(a) if a <= max_hours.saturating_mul(HOUR_MS) => None,
        age_ms => Some(Finding::NoGoodBackup { age_ms, max_hours }),
    }
}
