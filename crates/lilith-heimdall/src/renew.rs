//! Renewals: every box and domain is reminded by default. Off is a named, explicit
//! choice ([`Renewal::without_reminder`]), so a forgotten row still warns.

use crate::Finding;

/// Days before expiry that a reminder fires (each one once, by the caller's ledger).
pub const DEFAULT_LEAD_DAYS: [i64; 3] = [30, 7, 1];
const DAY_MS: i64 = 86_400_000;

/// What is being renewed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Box,
    Domain,
}

/// One thing that expires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Renewal {
    pub name: String,
    pub kind: Kind,
    pub expires_ms: i64,
    remind: bool,
    /// Why reminders are off (required to turn them off).
    pub off_reason: Option<String>,
}

impl Renewal {
    /// A renewal with reminders ON (the default for every box and domain).
    pub fn new(name: &str, kind: Kind, expires_ms: i64) -> Self {
        Self {
            name: name.into(),
            kind,
            expires_ms,
            remind: true,
            off_reason: None,
        }
    }

    /// Reminders off, with the reason recorded (an empty reason keeps them on).
    pub fn without_reminder(mut self, reason: &str) -> Self {
        if !reason.trim().is_empty() {
            self.remind = false;
            self.off_reason = Some(reason.trim().into());
        }
        self
    }

    pub fn reminds(&self) -> bool {
        self.remind
    }
}

/// Renewals inside the longest lead window (or already past) at `now_ms`, soonest
/// first. Rows with reminders off are skipped; nothing else is.
pub fn due(items: &[Renewal], now_ms: i64) -> Vec<Finding> {
    let lead = DEFAULT_LEAD_DAYS.iter().copied().max().unwrap_or(30);
    let mut hits: Vec<(i64, &Renewal)> = items
        .iter()
        .filter(|r| r.remind)
        .map(|r| ((r.expires_ms - now_ms).div_euclid(DAY_MS), r))
        .filter(|(d, _)| *d <= lead)
        .collect();
    hits.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.name.cmp(&b.1.name)));
    hits.into_iter()
        .map(|(days_left, r)| Finding::RenewalDue {
            name: r.name.clone(),
            days_left,
        })
        .collect()
}
