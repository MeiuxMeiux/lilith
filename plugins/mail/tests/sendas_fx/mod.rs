//! Send-as rig: the mail Fx (replay egress, recorder) with the product domain set to
//! nocturne.example and the mailbox addresses (bookings: inbox, press: both, info:
//! catch-all). Deliveries reuse the recorded inbound payloads (fixtures/boxes).
#![allow(dead_code)]

use mail::hooks::inbound;
use mail::send::{drain, testmode, Drained, Limits};
use serde_json::Value;

use crate::common::{block_on, Fx, NOW};

pub const OWNER: (&str, bool) = ("owner-1", true);
pub const ALLOWED: &str = "keeper@nocturne-team.example";

pub fn fixture(name: &str) -> Value {
    let p = format!("{}/tests/fixtures/boxes/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

pub fn fx() -> Fx {
    let fx = Fx::new();
    sql(
        &fx,
        "INSERT INTO mail_settings (key, value, updated_ms)
         VALUES ('boxes.domain', 'nocturne.example', 0)",
    );
    sql(
        &fx,
        "INSERT INTO mail_addresses (local_part, display_name, mode, signature, is_catch_all,
            created_ms, updated_ms) VALUES ('bookings', 'Bookings', 'inbox', 'Nocturne bookings', 0, 0, 0),
            ('press', 'Press', 'both', '', 0, 0, 0), ('info', 'Info', 'inbox', '', 1, 0, 0)",
    );
    fx
}

pub fn sql(fx: &Fx, q: &str) {
    fx.store.write(|c| c.execute(q, [])).unwrap();
}

pub fn rows<T: lilith_store::FromRow>(fx: &Fx, q: &str) -> Vec<T> {
    fx.store.read(|c| c.all(q, [])).unwrap()
}

/// Deliver a payload `dt` ms after NOW.
pub fn post(fx: &Fx, v: &Value, dt: i64) {
    inbound::store(&fx.ctx(), v, NOW + dt).unwrap();
}

/// A fixture re-addressed to `to` with a fresh provider id.
pub fn to(name: &str, to: &str, pid: &str) -> Value {
    let mut v = fixture(name);
    v["To"] = to.into();
    v["ToFull"] = serde_json::json!([{ "Email": to, "Name": "", "MailboxHash": "" }]);
    v["OriginalRecipient"] = to.into();
    v["MessageID"] = pid.into();
    v["Attachments"] = serde_json::json!([]);
    v
}

pub fn test_mode(fx: &Fx, on: bool) {
    let allow = vec![ALLOWED.to_string()];
    testmode::set(&fx.ctx(), OWNER, Some(on), Some(&allow), NOW)
        .unwrap()
        .unwrap();
}

pub fn run(fx: &Fx) -> Drained {
    block_on(drain(&fx.ctx(), &fx.sealer, Limits::default(), NOW)).unwrap()
}

/// (status, last_error) of every outbox row, oldest first.
pub fn outbox(fx: &Fx) -> Vec<(String, Option<String>)> {
    rows(fx, "SELECT status, last_error FROM mail_outbox ORDER BY id")
}

/// The JSON body of the n-th recorded egress call.
pub fn sent(fx: &Fx, n: usize) -> Value {
    let seen = fx.egress.seen.lock().unwrap();
    serde_json::from_slice(seen[n].body.as_ref().unwrap()).unwrap()
}
