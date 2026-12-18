//! W5-07c shared kit (`mod intake_kit;` beside `mod rig;`): one kernel `ManualClock`
//! installed as the intake guard's clock before any boot; pricing + intake enabled, the
//! Nocturne book saved through /p/pricing, open booking rules saved through the
//! plugin-settings route; guest form, inquiry, quote and slot helpers.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::Request;
use lilith_auth::rbac;
use lilith_kernel::limits::ManualClock;
use lilithd::audit::ChainHook;
use serde_json::{json, Value};

use crate::rig::{self, parse, Rig, Who};

/// Past the forms' `min_ms` (1.5 s).
pub const HUMAN_MS: u64 = 2_000;
pub const HOUR: i64 = 3_600_000;
const FIX: &str = "../../crates/lilith-pricing/tests/fixtures";

/// The binary's clock (installed on first use; every later boot's guard reads it).
pub fn clock() -> &'static ManualClock {
    crate::rig::clocks::intake()
}

/// Every day open `open`..`close` in UTC, `slot` minutes, no lead time, 48 a day.
pub fn rules(open: &str, close: &str, slot: u32) -> Value {
    let mut hours = serde_json::Map::new();
    for d in ["mon", "tue", "wed", "thu", "fri", "sat", "sun"] {
        hours.insert(format!("{d}_open"), json!(open));
        hours.insert(format!("{d}_close"), json!(close));
    }
    json!({ "tz": "UTC", "slot_minutes": slot, "lead_hours": 0, "max_per_day": 48,
        "blocked": "", "hours": hours })
}

/// Save intake settings as `owner` through the plugin-settings route.
pub async fn save_rules(r: &Rig, owner: &Who, rules: &Value) {
    let body = json!({ "settings": rules }).to_string();
    let url = "/admin/api/plugins/intake/settings";
    let (code, _, text) = r.call("PUT", url, Some(owner), true, Some(&body)).await;
    assert_eq!(code, 200, "{text}");
}

fn fixture(name: &str) -> Value {
    let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(FIX)
        .join(name);
    parse(&std::fs::read_to_string(p).unwrap())
}

/// A booted product with pricing (Nocturne book) and intake (open rules) enabled.
pub fn rig() -> (Rig, Who) {
    clock();
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    p.enable("pricing").unwrap();
    p.enable("intake").unwrap();
    let owner = r.owner();
    (r, owner)
}

/// [`rig`] plus the book and open rules saved.
pub async fn ready() -> (Rig, Who) {
    let (r, owner) = rig();
    let doc = json!({ "book": fixture("nocturne_book.json"),
        "policy": fixture("nocturne_policy.json") })
    .to_string();
    let url = "/p/pricing/admin/book";
    let (code, _, text) = r.call("PUT", url, Some(&owner), true, Some(&doc)).await;
    assert_eq!(code, 200, "{text}");
    save_rules(&r, &owner, &rules("00:00", "23:59", 60)).await;
    (r, owner)
}

pub fn member(r: &Rig, owner: &Who, name: &str, role: &str) -> Who {
    let st = &r.booted.state;
    let user = rbac::in_tx(&st.store, |c| {
        rbac::create_user(c, &ChainHook, owner.user, name, role)
    })
    .unwrap();
    r.who(user)
}

pub fn count(r: &Rig, q: &str) -> i64 {
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(i64,)>(q, [])).unwrap().0
}

/// `method url` as a stranger with an optional JSON body: (status, JSON or Null).
pub async fn guest(r: &Rig, method: &str, url: &str, body: Option<&Value>) -> (u16, Value) {
    let mut b = Request::builder().method(method).uri(url);
    if body.is_some() {
        b = b.header("content-type", "application/json");
    }
    let text = body.map(Value::to_string).unwrap_or_default();
    let (code, _, text) = r.send(b.body(Body::from(text)).unwrap()).await;
    let v = if text.is_empty() || !text.starts_with('{') {
        Value::Null
    } else {
        parse(&text)
    };
    (code, v)
}

/// Fresh guard fields for the form `kind` (clock moved past `min_ms`), honeypot empty.
pub async fn form(r: &Rig, kind: &str) -> Value {
    let (code, f) = guest(r, "GET", &format!("/p/intake/form/{kind}"), None).await;
    assert_eq!(code, 200, "{f}");
    clock().advance(HUMAN_MS);
    let mut b = f["fields"].clone();
    assert!(b["_t"].is_string() && b["_n"].is_string(), "{b}");
    b["website"] = json!("");
    b
}

/// Post one inquiry as a stranger; returns the status.
pub async fn inquire(r: &Rig, need: &str) -> u16 {
    let mut b = form(r, "inquiry").await;
    b["contact"] = json!("ada@nocturne.example");
    b["need"] = json!(need);
    guest(r, "POST", "/p/intake/inquiry", Some(&b)).await.0
}

/// The newest inquiry's id and status.
pub fn newest(r: &Rig) -> (String, String) {
    let q = "SELECT id, status FROM intake_inquiries ORDER BY created_ms DESC, id DESC LIMIT 1";
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(String, String)>(q, [])).unwrap()
}

/// The admin quote body (two setup hours, one licence, valid a week).
pub fn quote_body() -> String {
    let req =
        json!({ "lines": [{ "sku": "NOC-SETUP", "qty": 2 }, { "sku": "NOC-APP", "qty": 1 }] });
    json!({ "request": req, "valid_days": 7 }).to_string()
}
