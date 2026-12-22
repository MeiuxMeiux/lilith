//! One vehicle, two bookers (features `runs` + `intake`): a scheduled run and a charter
//! request may not overlap, buffer included. Each side asks the other inside its own
//! `BEGIN IMMEDIATE`; SQLite has one writer, so the second of two racing writes sees the
//! first. A plugin that was never enabled has no table and blocks nothing; any other
//! error refuses the write.

use std::sync::Arc;

use lilith_plugin_intake::Intake;
use lilith_plugin_runs::Busy;
use lilith_store::{Conn, Result, Store};

fn has(c: &Conn<'_>, table: &str) -> Result<bool> {
    let q = "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1";
    Ok(c.one::<(i64,)>(q, [table])?.0 > 0)
}

/// Does a run that is not cancelled (open or still closed) overlap `[s, e)` ms?
pub fn run_on(c: &Conn<'_>, s: i64, e: i64) -> Result<bool> {
    let q = "SELECT COUNT(*) FROM runs_items
             WHERE cancelled = 0 AND starts_ms < ?2 AND ?1 < ends_ms";
    Ok(has(c, "runs_items")? && c.one::<(i64,)>(q, (s, e))?.0 > 0)
}

/// Is a charter held, accepted or booked over the asked time?
pub fn charter_on(store: &Store) -> Busy {
    let (s, st) = (store.clone(), store.clone());
    let intake = Intake::new(s.clone(), Arc::new(move || super::intake::settings(&s)));
    Arc::new(move |a, b| match st.read(|c| has(c, "intake_requests")) {
        Ok(false) => false,
        Ok(true) => intake.taken(a, b).unwrap_or(true),
        Err(_) => true,
    })
}
