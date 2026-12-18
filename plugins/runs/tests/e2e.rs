//! A seeded Nocturne run, bookable end to end over HTTP with manual payment.

mod common;

use common::*;
use serde_json::Value;

async fn post(app: &axum::Router, uri: &str, user: &str, body: &str) -> (u16, Value) {
    let (c, v) = web::call(app, "POST", uri, user, body).await;
    (c.as_u16(), v)
}

#[tokio::test]
async fn seeded_nocturne_run_end_to_end_with_manual_payment() {
    let g = rig();
    let app = g.app();
    let tpl = r#"{"name": "Nocturne Sunday", "weekdays": [0], "start_min": 660, "from_day": "2026-12-13",
                 "to_day": "2026-12-20", "tz": "America/New_York", "active": true}"#;
    let (c, v) = post(&app, "/api/admin/templates", "admin", tpl).await;
    assert_eq!(c, 200, "{v}");
    let id = v["data"].as_str().unwrap();
    let (_, v) = post(
        &app,
        &format!("/api/admin/templates/{id}/generate"),
        "admin",
        "",
    )
    .await;
    let run = v["data"][0].as_str().unwrap().to_string();
    assert_eq!(v["data"].as_array().unwrap().len(), 2);
    let (c, _) = web::call(
        &app,
        "PUT",
        &format!("/api/admin/runs/{run}"),
        "admin",
        r#"{"open": true}"#,
    )
    .await;
    assert_eq!(c, 200);
    let (c, _) = web::call(
        &app,
        "PUT",
        "/api/admin/config/booking_enabled",
        "admin",
        r#"{"value": "true"}"#,
    )
    .await;
    assert_eq!(c, 422, "the booking switch is the host's Readiness switch");
    g.r.set_booking(true).unwrap();
    let (c, v) = post(
        &app,
        &format!("/api/runs/{run}/hold"),
        "ana",
        r#"{"dependent": "ana-kid1"}"#,
    )
    .await;
    assert_eq!(c, 200, "{v}");
    let seat = v["data"]["id"].as_str().unwrap().to_string();
    let (c, v) = post(
        &app,
        &format!("/api/admin/seats/{seat}/paid"),
        "admin",
        r#"{"method": "cash", "cents": 10000, "note": "Nocturne desk"}"#,
    )
    .await;
    assert_eq!((c, v["data"]["paid_cents"].as_i64()), (200, Some(10000)));
    g.pass("ana-kid1");
    for c in [
        "waiver",
        "venue_member",
        "venue_waiver",
        "emergency",
        "pickup",
    ] {
        g.r.set_check(&seat, c, true, "", "staff1").unwrap();
    }
    let (c, v) = post(&app, &format!("/api/seats/{seat}/confirm"), "ana", "").await;
    assert_eq!((c, v["data"]["state"].as_str()), (200, Some("confirmed")));
    let (_, v) = web::call(
        &app,
        "GET",
        &format!("/api/admin/runs/{run}/board"),
        "admin",
        "",
    )
    .await;
    assert_eq!(v["data"]["rows"][0]["paid"]["total"].as_i64(), Some(10000));
    let ev = g.r.seat_events(&seat).unwrap();
    assert_eq!(
        ev.iter().map(|e| e.0.as_str()).collect::<Vec<_>>(),
        ["hold", "paid", "check", "check", "check", "check", "check", "confirm"]
    );
}
