//! Admin-editable settings (`runs_config`, seeded by the migration): the booking switch (set
//! only by the host's Readiness switch, `set_booking`),
//! default seats and list price, hold and offer windows, block length, sibling rule,
//! policy version and operator-cancel refund percent.

use lilith_store::Conn;

use crate::model::{Error, Result};
use crate::Runs;

/// Keys an admin may set, and whether the value is a bool (else a non-negative integer).
const KEYS: [(&str, bool); 10] = [
    ("booking_enabled", true),
    ("seats", false),
    ("list_cents", false),
    ("hold_minutes", false),
    ("offer_hours", false),
    ("block_minutes", false),
    ("sibling_on", true),
    ("sibling_pct", false),
    ("policy_version", false),
    ("operator_refund_pct", false),
];

/// The settings, read inside the caller's transaction.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Cfg {
    pub booking_enabled: bool,
    pub seats: i64,
    pub list_cents: i64,
    pub hold_ms: i64,
    pub offer_ms: i64,
    pub block_minutes: i64,
    pub sibling_on: bool,
    pub sibling_pct: i64,
    pub policy_version: i64,
    pub operator_refund_pct: i64,
}

pub(crate) fn load(t: &Conn<'_>) -> lilith_store::Result<Cfg> {
    let rows: Vec<(String, String)> = t.all("SELECT key, value FROM runs_config", [])?;
    let get = |k: &str| rows.iter().find(|r| r.0 == k).map_or("", |r| r.1.as_str());
    let n = |k: &str| get(k).parse::<i64>().unwrap_or(0);
    Ok(Cfg {
        booking_enabled: get("booking_enabled") == "true",
        seats: n("seats"),
        list_cents: n("list_cents"),
        hold_ms: n("hold_minutes") * 60_000,
        offer_ms: n("offer_hours") * 3_600_000,
        block_minutes: n("block_minutes"),
        sibling_on: get("sibling_on") == "true",
        sibling_pct: n("sibling_pct").clamp(0, 100),
        policy_version: n("policy_version"),
        operator_refund_pct: n("operator_refund_pct").clamp(0, 100),
    })
}

impl Runs {
    pub fn config(&self) -> Result<Cfg> {
        Ok(self.db.read(load)?)
    }

    /// Set one known key (bools as `true`/`false`, the rest non-negative integers). The
    /// booking switch is not one: the host's Readiness switch sets it (`set_booking`).
    pub fn set_config(&self, key: &str, value: &str) -> Result<()> {
        if key == "booking_enabled" {
            return Err(Error::UseReadiness);
        }
        self.write_config(key, value)
    }

    /// Taking bookings on or off: called by the host when its Readiness switch changes
    /// (and at boot), so the one switch is what holds and offers read.
    pub fn set_booking(&self, on: bool) -> Result<()> {
        self.write_config("booking_enabled", if on { "true" } else { "false" })
    }

    fn write_config(&self, key: &str, value: &str) -> Result<()> {
        let Some((_, is_bool)) = KEYS.iter().find(|k| k.0 == key) else {
            return Err(Error::Invalid(format!("unknown setting {key}")));
        };
        let ok = if *is_bool {
            value == "true" || value == "false"
        } else {
            value.parse::<u32>().is_ok()
        };
        if !ok {
            return Err(Error::Invalid(format!("bad value for {key}")));
        }
        self.db.write(|t| {
            t.execute(
                "INSERT INTO runs_config (key, value) VALUES (?1, ?2)
                 ON CONFLICT (key) DO UPDATE SET value = excluded.value",
                (key, value),
            )
        })?;
        Ok(())
    }
}
