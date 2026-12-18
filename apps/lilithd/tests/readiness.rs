//! DD-14 readiness: a guarded switch is refused while a needed check is red, allowed once green;
//! the owner's override needs step-up and a reason, is audited and stays listed red; a check
//! that panics counts red; only the owner can override; product rows come from a file.
//! Each app has its own registry (`AppState.readiness`); ids stay distinct per test anyway.

mod readiness_fx;
use crate::rig;

use lilithd::wire::readiness as rd;
use readiness_fx::{admin, audits, call, mount};
use serde_json::Value;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[tokio::test]
async fn red_refuses_green_allows() {
    let mut r = rig::rig();
    mount(&mut r);
    let owner = r.owner();
    let green = Arc::new(AtomicBool::new(false));
    let g = green.clone();
    r.booted
        .state
        .readiness
        .check("t1.price", "Price set", "#/settings", move |_| {
            match g.load(Ordering::SeqCst) {
                true => Ok(()),
                false => Err("No price yet.".into()),
            }
        });
    r.booted
        .state
        .readiness
        .switch("t1.enabled", "Take bookings", &["t1.price"]);
    let url = "/admin/api/switches/t1.enabled";
    let (code, v) = call(&r, "PUT", url, &owner, Some(r#"{"on":true}"#)).await;
    assert_eq!((code, v["error"].as_str()), (409, Some("not_ready")), "{v}");
    assert_eq!(v["red"], serde_json::json!(["t1.price"]));
    assert!(!rd::is_on(&r.booted.state, "t1.enabled"));

    let (_, v) = call(&r, "GET", "/admin/api/readiness", &owner, None).await;
    let c = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "t1.price")
        .unwrap();
    assert_eq!(
        (c["ok"].as_bool(), c["reason"].as_str()),
        (Some(false), Some("No price yet."))
    );
    assert_eq!(c["fix"], "#/settings");

    green.store(true, Ordering::SeqCst);
    let (code, v) = call(&r, "PUT", url, &owner, Some(r#"{"on":true}"#)).await;
    assert_eq!(
        (code, v["on"].as_bool(), &v["override"]),
        (200, Some(true), &Value::Null),
        "{v}"
    );
    assert!(rd::is_on(&r.booted.state, "t1.enabled"));
    assert_eq!(audits(&r, "readiness.switch"), 1);

    let unknown = "/admin/api/switches/t1.nope";
    let (code, _) = call(&r, "PUT", unknown, &owner, Some(r#"{"on":true}"#)).await;
    assert_eq!(code, 404);
}

#[tokio::test]
async fn owner_override_needs_step_up_is_audited_and_stays_red() {
    let mut r = rig::rig();
    mount(&mut r);
    let owner = r.owner();
    let editor = r.editor(&owner);
    let admin = admin(&r, &owner);
    r.booted
        .state
        .readiness
        .check("t2.policy", "Refund policy", "javascript:alert(1)", |_| {
            Err("Draft.".into())
        });
    r.booted
        .state
        .readiness
        .switch("t2.enabled", "Take bookings", &["t2.policy", "t2.ghost"]);
    let url = "/admin/api/switches/t2.enabled";
    let body = r#"{"on":true,"override":true,"reason":"Owner opening a soft launch"}"#;

    let (code, _) = call(&r, "PUT", url, &admin, Some(body)).await;
    assert_eq!(code, 403, "only the owner overrides");
    let (code, v) = call(&r, "PUT", url, &owner, Some(body)).await;
    assert_eq!(
        (code, v["error"].as_str()),
        (401, Some("step_up_required")),
        "{v}"
    );
    let owner = r.step_up(&owner);
    let short = r#"{"on":true,"override":true,"reason":"because"}"#;
    let (code, _) = call(&r, "PUT", url, &owner, Some(short)).await;
    assert_eq!(code, 400, "a reason of 10+ chars");
    assert!(!rd::is_on(&r.booted.state, "t2.enabled"));

    let (code, v) = call(&r, "PUT", url, &owner, Some(body)).await;
    assert_eq!((code, v["on"].as_bool()), (200, Some(true)), "{v}");
    assert_eq!(
        v["override"]["red"],
        serde_json::json!(["t2.policy", "t2.ghost"])
    );
    assert_eq!(audits(&r, "readiness.override"), 1);

    let (_, v) = call(&r, "GET", "/admin/api/readiness", &owner, None).await;
    let s = v["switches"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["key"] == "t2.enabled")
        .unwrap();
    assert_eq!(s["on"], true);
    assert_eq!(
        s["red"],
        serde_json::json!(["t2.policy", "t2.ghost"]),
        "still listed red"
    );
    assert_eq!(s["override"]["reason"], "Owner opening a soft launch");
    let c = v["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == "t2.policy")
        .unwrap();
    assert_eq!(c["fix"], "", "unsafe fix link blanked");

    let (code, v) = call(&r, "PUT", url, &admin, Some(r#"{"on":false}"#)).await;
    assert_eq!(
        (code, v["on"].as_bool(), &v["override"]),
        (200, Some(false), &Value::Null)
    );
    let (code, _) = call(&r, "GET", "/admin/api/readiness", &admin, None).await;
    assert_eq!(code, 200);
    let (code, _) = call(&r, "GET", "/admin/api/readiness", &editor, None).await;
    assert_eq!(code, 403, "no settings.edit");
}
