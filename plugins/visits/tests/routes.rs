//! The API: a seeded Nocturne week reads back through summary / pages / referrers /
//! devices for `visits.view`; forget and retention need the owner's step-up, audited.

use crate::common;

use axum::http::StatusCode;
use common::api::{call, seed};
use common::rig;

#[test]
fn a_seeded_week_reads_back_for_visits_view() {
    let r = rig("visits_routes");
    seed(&r);
    let (code, s) = call(
        &r,
        "GET",
        "/api/summary?from=2026-03-08&to=2026-03-14",
        "s=admin",
    );
    assert_eq!(code, StatusCode::OK, "{s}");
    assert_eq!(
        (s["total"].as_i64(), s["anonymous"].as_i64()),
        (Some(5), Some(1))
    );
    assert_eq!(s["days"].as_array().unwrap().len(), 2);
    let (_, p) = call(&r, "GET", "/api/pages", "s=admin");
    assert_eq!(p["rows"][0], serde_json::json!({"path": "/", "n": 3}));
    assert!(p.to_string().contains("(404)") && !p.to_string().contains("nope"));
    let (_, f) = call(&r, "GET", "/api/referrers", "s=admin");
    assert!(f["rows"].to_string().contains("search.example"));
    let (_, d) = call(&r, "GET", "/api/devices", "s=admin");
    assert!(d["rows"].to_string().contains("mobile"));
    assert!(d["countries"].to_string().contains("BR"));
}

#[test]
fn reads_need_a_session_and_visits_view() {
    let r = rig("visits_perm");
    assert_eq!(
        call(&r, "GET", "/api/summary", "").0,
        StatusCode::UNAUTHORIZED
    );
    assert_eq!(
        call(&r, "GET", "/api/summary", "s=editor").0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        call(&r, "GET", "/api/summary?from=junk", "s=admin").0,
        StatusCode::BAD_REQUEST
    );
}

#[test]
fn forget_is_owner_only_with_step_up_and_audited() {
    let r = rig("visits_forget");
    seed(&r);
    let uri = "/api/forget?before=2026-03-14";
    assert_eq!(call(&r, "POST", uri, "s=admin;up").0, StatusCode::FORBIDDEN);
    assert_eq!(call(&r, "POST", uri, "s=owner").1["error"], "step_up");
    let (code, v) = call(&r, "POST", uri, "s=owner;up");
    assert_eq!(
        (code, v["deleted"].as_i64()),
        (StatusCode::OK, Some(3)),
        "{v}"
    );
    let s = r.tally.summary(0, 1_000_000).unwrap();
    assert_eq!(
        s["days"].as_array().unwrap().len(),
        1,
        "only the older day went"
    );
    assert_eq!(
        *r.audit.lock().unwrap(),
        vec!["owner visits.forget 2026-03-14"]
    );
}
