//! Request rig: the library rig with request mode switched on. Owner tz New York,
//! Mondays off, 48h lead, 12 months ahead, 5-day holds, one a day, a Christmas
//! blackout, 30-minute buffer. "Nocturne" addresses only.
#![allow(dead_code)]

#[path = "../common/mod.rs"]
mod common;

use lilith_anansi::Verdict;
use lilith_plugin_intake::request::{NewRequest, ReqAction, ReqMove, ReqStatus};
use lilith_plugin_intake::IntakeError;
use serde_json::{json, Map, Value};

#[allow(unused_imports)]
pub use common::{local, rig, Rig, DAY, HOUR, NOW};

pub const REQ: &str = r#"{"tz":"America/New_York","requests":{"enabled":true,
  "lead_hours":48,"horizon_months":12,"hold_days":5,"max_open_per_email":3,
  "per_email_hour":3,"per_day":1,"buffer_minutes":30,"max_hours":12,
  "days":"tue,wed,thu,fri,sat,sun","blackouts":"2026-12-24..2026-12-26"}}"#;

pub fn on() -> Rig {
    let r = rig();
    r.save(REQ);
    r
}

pub fn details() -> Map<String, Value> {
    let v = json!({"kind": "private party", "venue": "Nocturne Hall", "city": "Lisbon"});
    v.as_object().unwrap().clone()
}

/// A request from `email` for 20:00-23:00 New York time on the given date.
pub fn ask(r: &Rig, email: &str, (y, m, d): (i16, i8, i8)) -> Result<String, IntakeError> {
    ask_at(r, email, local(y, m, d, 20, 0), local(y, m, d, 23, 0))
}

pub fn ask_at(r: &Rig, email: &str, start: i64, end: i64) -> Result<String, IntakeError> {
    let n = NewRequest {
        email,
        name: "Ada Nocturne",
        start_ms: start,
        end_ms: end,
        details: details(),
        source: "site:book",
    };
    r.intake
        .submit_request(&n, Verdict::Ham)
        .map(|id| id.to_string())
}

pub fn act(r: &Rig, id: &str, a: ReqAction, override_ok: bool) -> Result<ReqStatus, IntakeError> {
    let m = ReqMove {
        actor: "nocturne-admin",
        override_ok,
        ..ReqMove::default()
    };
    r.intake.act_request(id, a, &m)
}

pub fn status(r: &Rig, id: &str) -> String {
    r.intake.get_request(id).unwrap().status
}
