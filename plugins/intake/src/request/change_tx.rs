//! Corrections (BK-06), the row helpers: what a correction asks for, the snapshot the
//! diff reads, and the status move used by both correct and undo.

use lilith_store::Conn;
use serde_json::{Map, Value};

use super::{guard::Allow, model::ReqStatus};
use crate::engine::change::Snapshot;

/// What to change; `None` keeps the current value.
#[derive(Debug, Clone, Default)]
pub struct Correction<'a> {
    pub actor: &'a str,
    pub note: &'a str,
    pub start_ms: Option<i64>,
    pub end_ms: Option<i64>,
    /// Replaces the details object as a whole.
    pub details: Option<Map<String, Value>>,
    /// Skip the live rules, the day cap and the overlap guard ("I know").
    pub override_ok: bool,
    /// "Shorter than my minimum, I know": skip `requests.min_hours` only.
    pub override_short: bool,
    /// Undo window in minutes (0 = no undo).
    pub undo_minutes: i64,
}

impl Correction<'_> {
    /// A new lead holds no time yet, so only its length is asked.
    pub(crate) fn allow(&self, from: ReqStatus) -> Allow {
        Allow {
            overlap: self.override_ok || from == ReqStatus::New,
            short: self.override_short,
        }
    }
}

pub(crate) fn snap(details: &str, start: i64, end: i64, tz: &str) -> Snapshot {
    Snapshot {
        start_ms: start,
        end_ms: end,
        tz: tz.into(),
        details: serde_json::from_str(details).unwrap_or(Value::Null),
    }
}

/// Move `id` (live) to `to` with the overlap guard unless `ov`; the trigger checks again.
pub(crate) fn take(
    t: &Conn<'_>,
    id: &str,
    to: &str,
    until: i64,
    ov: bool,
    now: i64,
) -> lilith_store::Result<()> {
    t.execute(
        "UPDATE intake_requests SET status = ?2, hold_until_ms = ?3, override_ok = ?4,
         updated_ms = ?5 WHERE id = ?1",
        (id, to, until, ov, now),
    )
    .map(|_| ())
}
