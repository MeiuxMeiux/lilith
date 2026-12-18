//! BK-10 scenario matrix, live part (the request mode and the BK-09 setup, over HTTP on
//! a booted daemon). S1: a DJ request is held, a second overlapping request is refused
//! on accept (409) unless the owner overrides; every move is on the audit chain. Setup:
//! the owner switches the booking preset in one tap and undoes it, both audited; members
//! cannot read it. S3, S4, S6, S7: booking_matrix_engine.rs; S5, S9: booking_matrix_stay.rs; S2: booking_matrix_seats.rs.
#![cfg(feature = "intake")]

mod intake_kit;
use crate::rig;

use intake_kit::{count, form, guest, member, rules, save_rules, HOUR};
use lilith_kernel::audit::{verify, Verdict};
use lilithd::wire::now_ms;
use rig::{parse, Rig, Who};
use serde_json::{json, Value};

const SETUP: &str = "/p/intake/admin/booking/setup";

async fn on(r: &Rig, owner: &Who) {
    let mut s = rules("00:00", "23:59", 60);
    s["requests"] = json!({ "enabled": true, "lead_hours": 0, "horizon_months": 12,
        "hold_days": 5, "max_open_per_email": 3, "per_email_hour": 3, "per_day": 1,
        "buffer_minutes": 0, "max_hours": 12, "days": "mon,tue,wed,thu,fri,sat,sun",
        "blackouts": "" });
    save_rules(r, owner, &s).await;
}

async fn ask(r: &Rig, email: &str, start: i64) -> String {
    let mut b = form(r, "request").await;
    b["email"] = json!(email);
    b["name"] = json!("Nocturne Guest");
    b["start_ms"] = json!(start.to_string());
    b["end_ms"] = json!((start + 3 * HOUR).to_string());
    let (code, v) = guest(r, "POST", "/p/intake/request", Some(&b)).await;
    assert_eq!(code, 202, "{v}");
    let q = "SELECT id FROM intake_requests WHERE email = ?1";
    let st = &r.booted.state.store;
    st.read(|c| c.one::<(String,)>(q, [email])).unwrap().0
}

async fn post(r: &Rig, who: &Who, url: &str, body: Value) -> (u16, Value) {
    let b = body.to_string();
    let (code, _, text) = r.call("POST", url, Some(who), true, Some(&b)).await;
    let v = (!text.is_empty()).then(|| parse(&text));
    (code, v.unwrap_or_default())
}

fn chain_ok(r: &Rig) {
    let st = &r.booted.state.store;
    assert!(
        matches!(verify(st).unwrap(), Verdict::Intact { .. }),
        "chain"
    );
}

#[tokio::test]
async fn s1_request_hold_accept_and_the_overlap_needs_an_override() {
    let (r, owner) = intake_kit::rig();
    on(&r, &owner).await;
    let start = (now_ms() / HOUR + 96) * HOUR;
    let a = ask(&r, "ada@nocturne.example", start).await;
    let b = ask(&r, "bo@nocturne.example", start + HOUR).await;
    let url = |id: &str, act: &str| format!("/p/intake/admin/requests/{id}/{act}");
    let (c, v) = post(&r, &owner, &url(&a, "hold"), json!({ "hold_days": 5 })).await;
    assert_eq!((c, v["status"].as_str()), (200, Some("held")), "{v}");
    let (c, v) = post(&r, &owner, &url(&b, "accept"), json!({})).await;
    assert_eq!(c, 409, "the held date is taken: {v}");
    assert!(["intake.taken", "intake.day_full"].contains(&v["error"].as_str().unwrap_or("")));
    let (c, v) = post(&r, &owner, &url(&b, "accept"), json!({ "override": true })).await;
    assert_eq!((c, v["status"].as_str()), (200, Some("accepted")), "{v}");
    let (c, v) = post(&r, &owner, &url(&a, "accept"), json!({ "override": true })).await;
    assert_eq!((c, v["status"].as_str()), (200, Some("accepted")), "{v}");
    let q = "SELECT COUNT(*) FROM audit_log WHERE action LIKE 'intake.request.%'";
    assert_eq!(count(&r, q), 3, "hold + two accepts on the chain");
    chain_ok(&r);
}

#[tokio::test]
async fn setup_switches_in_one_tap_and_undoes_on_the_audit_chain() {
    let (r, owner) = intake_kit::rig();
    on(&r, &owner).await;
    let ada = member(&r, &owner, "Nocturne Ada", "member");
    assert_eq!(r.call("GET", SETUP, Some(&ada), false, None).await.0, 403);
    let (c, _, text) = r.call("GET", SETUP, Some(&owner), false, None).await;
    let v = parse(&text);
    assert_eq!(
        (c, v["current"]["id"].as_str()),
        (200, Some("request-confirm")),
        "{text}"
    );
    assert_eq!(v["zone"], "UTC", "the owner tz when the preset sets none");
    let n = v["alternatives"].as_array().map_or(0, Vec::len);
    assert!((2..=4).contains(&n), "{n} alternatives");

    let (c, v) = post(&r, &ada, SETUP, json!({ "to": "group-party" })).await;
    assert_eq!(c, 403, "a member cannot switch: {v}");
    let (c, v) = post(&r, &owner, SETUP, json!({ "to": "group-party" })).await;
    assert_eq!(
        (c, v["current"]["mode"].as_str()),
        (200, Some("group")),
        "{v}"
    );
    let (c, v) = post(&r, &owner, &format!("{SETUP}/undo"), json!({})).await;
    assert_eq!(
        (c, v["current"]["id"].as_str()),
        (200, Some("request-confirm")),
        "{v}"
    );
    let q = "SELECT COUNT(*) FROM audit_log WHERE action LIKE 'intake.setup.%'";
    assert_eq!(count(&r, q), 2, "switch + undo on the chain");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM intake_setup"), 2);
    chain_ok(&r);
}
