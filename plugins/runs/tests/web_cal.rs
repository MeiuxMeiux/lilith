//! DD-25 red row (runs panel): the staff calendar and template list the admin panel loads,
//! and the template edit; staff only.

mod common;

use common::*;
use serde_json::Value;

async fn call(app: &axum::Router, m: &str, uri: &str, user: &str, body: &str) -> (u16, Value) {
    let (c, v) = web::call(app, m, uri, user, body).await;
    (c.as_u16(), v)
}

const DEC: &str = "/api/admin/runs?from=2026-12-01&to=2026-12-31";

#[tokio::test]
async fn calendar_lists_runs_with_counts_and_price() {
    let g = rig();
    let run = g.open_run();
    g.pass("ana-kid1");
    g.pass("ana-kid2");
    let a = |d: &str| lilith_plugin_runs::tx::Ask {
        dependent: d.into(),
        ..Default::default()
    };
    g.r.hold(&run, "ana", &a("ana-kid1")).unwrap();
    let paid = g.r.hold(&run, "ana", &a("ana-kid2")).unwrap().id;
    let _ = g.r.confirm_checked(&paid, "admin"); // checks open: pending_checks
    assert_ne!(g.r.seat(&paid).unwrap().state, "held");
    let app = g.app();

    let (c, v) = call(&app, "GET", DEC, "admin", "").await;
    assert_eq!(c, 200, "{v}");
    let runs = v["data"]["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 1, "{v}");
    let r = &runs[0];
    assert_eq!(r["id"], run.as_str());
    assert_eq!(r["title"], "Nocturne Sunday");
    assert_eq!(
        (r["held"].as_i64(), r["booked"].as_i64()),
        (Some(1), Some(1))
    );
    assert_eq!(r["open"], true);
    assert!(
        r["seats"].as_i64().unwrap() > 0 && r["price"]["list"].is_i64(),
        "{r}"
    );
    assert!(r["ends"].as_i64() > r["starts"].as_i64());

    let (_, v) = call(
        &app,
        "GET",
        "/api/admin/runs?from=2027-01-01&to=2027-01-31",
        "admin",
        "",
    )
    .await;
    assert_eq!(v["data"]["runs"], serde_json::json!([]));
    for bad in [
        "/api/admin/runs",
        "/api/admin/runs?from=2026-12-31&to=2026-12-01",
    ] {
        let (c, _) = call(&app, "GET", bad, "admin", "").await;
        assert!(c == 400 || c == 422, "{bad}: {c}");
    }
}

#[tokio::test]
async fn templates_list_and_edit_generates_new_dates() {
    let g = rig();
    let id = g.r.add_template(&sunday(240)).unwrap();
    assert_eq!(g.r.generate(&id).unwrap().len(), 1);
    let app = g.app();

    let (c, v) = call(&app, "GET", "/api/admin/templates", "admin", "").await;
    assert_eq!(c, 200, "{v}");
    let t = &v["data"]["templates"][0];
    assert_eq!(
        (t["id"].as_str(), t["start"].as_str()),
        (Some(id.as_str()), Some("11:00"))
    );
    assert_eq!(
        (t["minutes"].as_i64(), t["on"].as_bool()),
        (Some(240), Some(true))
    );
    assert_eq!(t["days"], serde_json::json!([0]));
    assert_eq!(
        (t["from"].as_str(), t["to"].as_str()),
        (Some("2026-12-13"), Some("2026-12-13"))
    );

    // Two more Sundays; the existing run is kept, not duplicated.
    let body = r#"{"name":"Nocturne Late","weekdays":[0],"start_min":660,"block_min":240,
        "from_day":"2026-12-13","to_day":"2026-12-27","skip":[],"tz":"America/New_York",
        "active":true}"#;
    let uri = format!("/api/admin/templates/{id}");
    let (c, v) = call(&app, "PUT", &uri, "admin", body).await;
    assert_eq!(c, 200, "{v}");
    assert_eq!(v["data"]["runs"], 2, "{v}");
    let (_, v) = call(&app, "GET", DEC, "admin", "").await;
    let runs = v["data"]["runs"].as_array().unwrap();
    assert_eq!(runs.len(), 3);
    assert!(runs.iter().all(|r| r["title"] == "Nocturne Late"));

    let (c, _) = call(&app, "PUT", "/api/admin/templates/nope", "admin", body).await;
    assert_eq!(c, 404);
    let off = body.replace("\"active\":true", "\"active\":false");
    let (c, v) = call(&app, "PUT", &uri, "admin", &off).await;
    assert_eq!((c, v["data"]["runs"].as_i64()), (200, Some(0)), "{v}");
    let bad = body.replace("2026-12-27", "2026-12-01");
    let (c, _) = call(&app, "PUT", &uri, "admin", &bad).await;
    assert_eq!(c, 422);
}

#[tokio::test]
async fn calendar_routes_are_staff_only() {
    let g = rig();
    let id = g.r.add_template(&sunday(240)).unwrap();
    let app = g.app();
    let uri = format!("/api/admin/templates/{id}");
    for (m, u) in [
        ("GET", DEC),
        ("GET", "/api/admin/templates"),
        ("PUT", uri.as_str()),
    ] {
        let body = r#"{"name":"x","weekdays":[0],"start_min":0,"from_day":"2026-12-13",
            "to_day":"2026-12-13","tz":"UTC","active":true}"#;
        assert_eq!(call(&app, m, u, "ana", body).await.0, 403, "{m} {u}");
        assert_eq!(call(&app, m, u, "ghost", body).await.0, 403, "{m} {u}");
    }
    assert_eq!(g.r.templates().unwrap()[0].title, "Nocturne Sunday");
}
