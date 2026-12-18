//! DD-25 red rows (flows f5, f7r): the trip rain check over HTTP grants credits and a
//! guardian spends them on a new hold; the default pickup stop change answers one notice
//! per guardian; staff-only and guardian-only where they should be.

mod common;

use common::*;
use serde_json::Value;

async fn call(app: &axum::Router, m: &str, uri: &str, user: &str, body: &str) -> (u16, Value) {
    let (c, v) = web::call(app, m, uri, user, body).await;
    (c.as_u16(), v)
}

fn hold(g: &Rig, run: &str, dep: &str) -> String {
    let a = lilith_plugin_runs::tx::Ask {
        dependent: dep.into(),
        ..Default::default()
    };
    g.r.hold(run, "ana", &a).unwrap().id
}

#[tokio::test]
async fn rain_check_credits_and_a_guardian_spends_them() {
    let g = rig();
    let run = g.open_run();
    let tp = lilith_plugin_runs::sched::Template {
        to_day: "2026-12-20".into(),
        ..sunday(240)
    };
    let next =
        g.r.generate(&g.r.add_template(&tp).unwrap())
            .unwrap()
            .pop()
            .unwrap();
    let open = serde_json::from_str(r#"{"open": true}"#).unwrap();
    g.r.edit_run(&next, &open).unwrap();
    let app = g.app();
    let seat = hold(&g, &run, "ana-kid1");
    g.r.mark(&seat, "cash", None, "", "staff").unwrap();
    let uri = format!("/api/admin/runs/{run}/rain-check");
    assert_eq!(call(&app, "POST", &uri, "ana", "{}").await.0, 403);
    let (c, v) = call(&app, "POST", &uri, "admin", "{}").await;
    assert_eq!(c, 200, "{v}");
    let credit = v["data"]["credit_cents"].as_i64().unwrap();
    assert!(credit > 0, "{v}");
    let (c, v) = call(&app, "GET", "/api/credits", "ana", "").await;
    assert_eq!((c, v["data"]["cents"].as_i64()), (200, Some(credit)), "{v}");
    let fresh = hold(&g, &next, "ana-kid1");
    let spend = format!("/api/seats/{fresh}/credit");
    let (c, v) = call(&app, "POST", &spend, "bo", "").await;
    assert_eq!(c, 403, "not bo's seat: {v}");
    let (c, v) = call(&app, "POST", &spend, "ana", "").await;
    assert_eq!(c, 200, "{v}");
    assert!(v["data"]["spent_cents"].as_i64().unwrap() > 0, "{v}");
    g.r.set_booking(false).unwrap();
    assert_eq!(call(&app, "POST", &spend, "ana", "").await.0, 403);
}

#[tokio::test]
async fn default_stop_change_notifies_each_guardian_once() {
    let g = rig();
    let run = g.open_run();
    let app = g.app();
    hold(&g, &run, "ana-kid1");
    hold(&g, &run, "ana-kid2");
    let stop = r#"{"name": "Nocturne Lot B", "address": "1 Nocturne Way", "note": "flagpole"}"#;
    assert_eq!(
        call(&app, "PUT", "/api/admin/stops", "ana", stop).await.0,
        403
    );
    let (c, v) = call(&app, "PUT", "/api/admin/stops", "admin", stop).await;
    assert_eq!(c, 200, "{v}");
    assert_eq!(
        v["data"]["guardians"].as_array().map(Vec::len),
        Some(1),
        "{v}"
    );
    let own = format!("/api/admin/runs/{run}/stop");
    let (c, v) = call(&app, "PUT", &own, "admin", r#"{"name": "Nocturne Gate"}"#).await;
    assert_eq!(c, 200, "{v}");
    let (c, v) = call(
        &app,
        "GET",
        &format!("/api/admin/stops?run={run}"),
        "admin",
        "",
    )
    .await;
    assert_eq!(c, 200, "{v}");
    assert!(v.to_string().contains("Nocturne Gate"), "{v}");
    assert_eq!(call(&app, "PUT", &own, "admin", "null").await.0, 200);
}
