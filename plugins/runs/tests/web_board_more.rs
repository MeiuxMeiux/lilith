//! Board routes, part two: the check list editor (never deletes; new ids from the label),
//! bulk confirm through the checks gate and the staff-only guard.

mod common;

use common::*;
use lilith_plugin_runs::tx::Ask;
use serde_json::Value;

async fn call(app: &axum::Router, m: &str, uri: &str, body: &str) -> (u16, Value) {
    let (c, v) = web::call(app, m, uri, "admin", body).await;
    (c.as_u16(), v)
}

fn seat(g: &Rig, run: &str, dep: &str) -> String {
    let a = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    g.r.hold(run, "ana", &a).unwrap().id
}

#[tokio::test]
async fn check_editor_lists_adds_and_switches_off() {
    let g = rig();
    let app = g.app();
    let (c, v) = call(&app, "GET", "/api/admin/checks", "").await;
    assert_eq!(c, 200, "{v}");
    let list = v["data"]["checks"].as_array().unwrap();
    assert_eq!(list.len(), 5);
    assert_eq!(list[0]["on"], true);
    let body = r#"{"checks": [
        {"id": "pickup", "label": "Pickup list", "required": false, "on": false},
        {"label": "Night lamp packed!", "required": true, "on": true}]}"#;
    let (c, v) = call(&app, "PUT", "/api/admin/checks", body).await;
    assert_eq!(c, 200, "{v}");
    let list = v["data"]["checks"].as_array().unwrap();
    assert_eq!(list.len(), 6, "never deleted: {v}");
    let lamp = list
        .iter()
        .find(|c| c["id"] == "night_lamp_packed")
        .unwrap();
    assert_eq!(
        (lamp["required"].as_bool(), lamp["on"].as_bool()),
        (Some(true), Some(true))
    );
    let pickup = list.iter().find(|c| c["id"] == "pickup").unwrap();
    assert_eq!(
        (pickup["label"].as_str(), pickup["on"].as_bool()),
        (Some("Pickup list"), Some(false))
    );
    let (c, _) = call(
        &app,
        "PUT",
        "/api/admin/checks",
        r#"{"checks": [{"label": " "}]}"#,
    )
    .await;
    assert_eq!(c, 422);
    assert!(g
        .audit
        .lock()
        .unwrap()
        .iter()
        .any(|a| a.1 == "runs.check.define"));
}

#[tokio::test]
async fn bulk_confirm_goes_through_the_gate() {
    let g = rig();
    let run = g.open_run();
    let (a, b) = (seat(&g, &run, "ana-kid1"), seat(&g, &run, "ana-kid2"));
    g.pass("ana-kid1");
    g.pass("ana-kid2");
    for c in [
        "waiver",
        "venue_member",
        "venue_waiver",
        "emergency",
        "pickup",
    ] {
        g.r.set_check(&a, c, true, "", "staff1").unwrap();
    }
    let body = format!(r#"{{"seats": ["{a}", "{b}"]}}"#);
    let (c, v) = call(
        &g.app(),
        "POST",
        &format!("/api/admin/runs/{run}/board/confirm"),
        &body,
    )
    .await;
    assert_eq!(c, 200, "{v}");
    let res = v["data"]["results"].as_array().unwrap();
    assert_eq!(
        (res[0]["ok"].as_bool(), res[0]["state"].as_str()),
        (Some(true), Some("confirmed"))
    );
    assert_eq!(
        (res[1]["ok"].as_bool(), res[1]["error"].as_str()),
        (Some(false), Some("requirements"))
    );
    assert_eq!(res[1]["unmet"].as_array().unwrap().len(), 5);
    assert_eq!(g.r.seat(&b).unwrap().state, "pending_checks");
}

#[tokio::test]
async fn board_routes_are_staff_only() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run, "ana-kid1");
    let app = g.app();
    let seats = format!(r#"{{"seats": ["{s}"], "check": "pickup", "ok": true}}"#);
    for (m, uri, body) in [
        ("GET", "/api/admin/checks".to_string(), ""),
        ("PUT", "/api/admin/checks".into(), r#"{"checks": []}"#),
        (
            "POST",
            format!("/api/admin/seats/{s}/checks/pickup"),
            r#"{"ok": true}"#,
        ),
        ("POST", format!("/api/admin/seats/{s}/confirm"), ""),
        ("POST", format!("/api/admin/runs/{run}/board/bulk"), &seats),
        (
            "POST",
            format!("/api/admin/runs/{run}/board/confirm"),
            &seats,
        ),
    ] {
        let (c, _) = web::call(&app, m, &uri, "ana", body).await;
        assert_eq!(c.as_u16(), 403, "{m} {uri}");
    }
}
