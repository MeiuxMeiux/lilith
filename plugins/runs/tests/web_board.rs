//! Board routes: the staff confirm goes through the checks gate (refused + audited while a
//! required check is red); the board carries the run, the check list, per-seat paid state,
//! who/when per check and the override; single and bulk check toggles log who.

mod common;

use common::*;
use lilith_plugin_runs::tx::Ask;
use serde_json::Value;

async fn post(app: &axum::Router, uri: &str, body: &str) -> (u16, Value) {
    let (c, v) = web::call(app, "POST", uri, "admin", body).await;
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
async fn http_confirm_with_an_unmet_required_check_is_refused_and_audited() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run, "ana-kid1");
    g.pass("ana-kid1");
    let app = g.app();
    let (c, v) = post(&app, &format!("/api/admin/seats/{s}/confirm"), "").await;
    assert_eq!((c, v["error"].as_str()), (409, Some("requirements")), "{v}");
    assert_eq!(v["unmet"].as_array().unwrap().len(), 5, "{v}");
    assert_eq!(g.r.seat(&s).unwrap().state, "pending_checks");
    let last = g.audit.lock().unwrap().last().unwrap().clone();
    assert_eq!(
        (last.0.as_str(), last.1.as_str()),
        ("admin", "runs.confirm.refused")
    );
    let (c, _) = web::call(
        &app,
        "POST",
        &format!("/api/admin/seats/{s}/confirm"),
        "ana",
        "",
    )
    .await;
    assert_eq!(c.as_u16(), 403, "a guardian cannot use the staff confirm");
    for c in [
        "waiver",
        "venue_member",
        "venue_waiver",
        "emergency",
        "pickup",
    ] {
        g.r.set_check(&s, c, true, "", "staff1").unwrap();
    }
    let (c, v) = post(&app, &format!("/api/admin/seats/{s}/confirm"), "").await;
    assert_eq!(
        (c, v["data"]["state"].as_str()),
        (200, Some("confirmed")),
        "{v}"
    );
}

#[tokio::test]
async fn override_needs_a_reason_and_names_the_unmet_checks() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run, "ana-kid1");
    let app = g.app();
    let uri = format!("/api/admin/seats/{s}/override");
    let (c, _) = post(&app, &uri, r#"{"reason": "ok"}"#).await;
    assert_eq!(c, 422);
    let (c, v) = post(&app, &uri, r#"{"reason": "Nocturne lead vouched"}"#).await;
    assert_eq!(
        (c, v["data"]["state"].as_str()),
        (200, Some("confirmed")),
        "{v}"
    );
    let o = &v["data"]["override"];
    assert_eq!(o["by"], "admin");
    assert!(
        o["reason"].as_str().unwrap().contains("[checks: waiver"),
        "{o}"
    );
    assert_eq!(o["at"].as_i64(), Some(NOW));
}

#[tokio::test]
async fn board_carries_run_checks_paid_and_who_when() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run, "ana-kid1");
    let app = g.app();
    let (c, v) = post(
        &app,
        &format!("/api/admin/seats/{s}/checks/pickup"),
        r#"{"ok": true}"#,
    )
    .await;
    assert_eq!(
        (c, v["data"]["checks"]["pickup"]["by"].as_str()),
        (200, Some("admin")),
        "{v}"
    );
    let paid = r#"{"method": "cashapp", "amount": 2500, "note": "Nocturne desk"}"#;
    let (c, _) = post(&app, &format!("/api/admin/seats/{s}/paid"), paid).await;
    assert_eq!(c, 200);
    let (c, v) = web::call(
        &app,
        "GET",
        &format!("/api/admin/runs/{run}/board"),
        "admin",
        "",
    )
    .await;
    assert_eq!(c.as_u16(), 200, "{v}");
    let d = &v["data"];
    assert_eq!(d["run"]["id"], run.as_str());
    assert_eq!(d["run"]["title"], "Nocturne Sunday");
    assert_eq!(d["run"]["tz"], "America/New_York");
    assert_eq!(d["run"]["cancelled"], false);
    assert_eq!(d["checks"].as_array().unwrap().len(), 5);
    assert_eq!(d["checks"][0]["required"], true);
    let r = &d["rows"][0];
    assert_eq!(
        (r["seat"].as_str(), r["kid"].as_str()),
        (Some(s.as_str()), Some("ana-kid1"))
    );
    assert_eq!(r["guardian"], "ana");
    assert_eq!(r["paid"]["state"], "partial");
    assert_eq!(r["paid"]["method"], "cashapp");
    assert_eq!(r["paid"]["cents"].as_i64(), Some(2500));
    assert!(r["paid"]["total"].as_i64().unwrap() > 2500);
    assert_eq!(r["checks"]["pickup"]["ok"], true);
    assert_eq!(r["checks"]["pickup"]["at"].as_i64(), Some(NOW));
    assert_eq!(r["checks"]["waiver"]["ok"], false);
    assert!(r["override"].is_null());
    let audit = g.audit.lock().unwrap();
    assert!(audit.iter().any(|a| a.1 == "runs.check" && a.0 == "admin"));
    assert!(audit.iter().any(|a| a.1 == "runs.paid"));
}
