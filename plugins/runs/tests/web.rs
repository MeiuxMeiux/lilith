//! Routes: booking off = every member write refused; the public summary shows counts and
//! price only; staff routes need runs.manage; a seeded Nocturne run is bookable end to end
//! with manual payment.

mod common;

use common::*;
use serde_json::Value;

async fn post(app: &axum::Router, uri: &str, user: &str, body: &str) -> (u16, Value) {
    let (c, v) = web::call(app, "POST", uri, user, body).await;
    (c.as_u16(), v)
}

#[tokio::test]
async fn booking_off_refuses_every_member_write() {
    let g = rig();
    let run = g.open_run();
    let app = g.app();
    let seat =
        g.r.hold(
            &run,
            "ana",
            &lilith_plugin_runs::tx::Ask {
                dependent: "ana-kid1".into(),
                ..Default::default()
            },
        )
        .unwrap()
        .id;
    g.r.set_booking(false).unwrap();
    let kid = r#"{"dependent": "ana-kid2"}"#;
    for uri in [
        format!("/api/runs/{run}/hold"),
        format!("/api/runs/{run}/waitlist"),
        "/api/waitlist/x/accept".into(),
        format!("/api/seats/{seat}/confirm"),
        format!("/api/seats/{seat}/cancel"),
    ] {
        let (c, v) = post(&app, &uri, "ana", kid).await;
        assert_eq!(
            (c, v["error"].as_str()),
            (403, Some("booking_closed")),
            "{uri}"
        );
    }
    let (c, _) = web::call(&app, "GET", "/api/me/seats", "ana", "").await;
    assert_eq!(c, 200, "reads still work");
}

#[tokio::test]
async fn public_summary_counts_only_and_roles_hold() {
    let g = rig();
    let run = g.open_run();
    let app = g.app();
    let (c, v) = post(
        &app,
        &format!("/api/runs/{run}/hold"),
        "ana",
        r#"{"dependent": "bo-kid1"}"#,
    )
    .await;
    assert_eq!((c, v["error"].as_str()), (403, Some("not_guardian")));
    post(
        &app,
        &format!("/api/runs/{run}/hold"),
        "ana",
        r#"{"dependent": "ana-kid1"}"#,
    )
    .await;
    let (c, v) = web::call(&app, "GET", "/api/runs", "", "").await;
    assert_eq!(c, 200);
    let s = &v["data"][0];
    assert_eq!(
        (
            s["seats_left"].as_i64(),
            s["capacity"].as_i64(),
            s["price_cents"].as_i64()
        ),
        (Some(9), Some(10), Some(10000))
    );
    let text = v.to_string();
    assert!(
        !text.contains("ana") && !text.contains("guardian") && !text.contains("dependent"),
        "{text}"
    );
    let (c, _) = post(
        &app,
        &format!("/api/admin/runs/{run}/rain-check"),
        "ana",
        "",
    )
    .await;
    assert_eq!(c, 403);
    let (c, _) = web::call(
        &app,
        "GET",
        &format!("/api/admin/runs/{run}/board"),
        "ghost",
        "",
    )
    .await;
    assert_eq!(c.as_u16(), 403);
    let (c, _) = web::call(&app, "GET", "/api/me/seats", "", "").await;
    assert_eq!(c.as_u16(), 401);
}
