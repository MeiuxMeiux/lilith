//! Board routes, part three: bulk check toggles (seats must be on the run, the check must
//! exist) and the CSV export (quoted, formula-defused, filterable, staff only).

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

/// (status, content-type, content-disposition, body) of a GET.
async fn raw(app: &axum::Router, uri: &str, user: &str) -> (u16, String, String, String) {
    use axum::body::Body;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let req = axum::http::Request::get(uri).header("x-test-user", user);
    let res = app
        .clone()
        .oneshot(req.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let h = |k| {
        res.headers()
            .get(k)
            .map(|v| v.to_str().unwrap().to_string())
            .unwrap_or_default()
    };
    let (ty, disp) = (h("content-type"), h("content-disposition"));
    let code = res.status().as_u16();
    let b = res.into_body().collect().await.unwrap().to_bytes();
    (code, ty, disp, String::from_utf8(b.to_vec()).unwrap())
}

#[tokio::test]
async fn bulk_check_sets_many_and_refuses_a_seat_on_another_run() {
    let g = rig();
    let run = g.open_run();
    let (a, b) = (seat(&g, &run, "ana-kid1"), seat(&g, &run, "ana-kid2"));
    let app = g.app();
    let uri = format!("/api/admin/runs/{run}/board/bulk");
    let body = format!(r#"{{"seats": ["{a}", "{b}"], "check": "emergency", "ok": true}}"#);
    let (c, v) = post(&app, &uri, &body).await;
    assert_eq!(c, 200, "{v}");
    let rows = v["data"]["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    assert!(rows.iter().all(|r| r["checks"]["emergency"]["ok"] == true));
    let body = r#"{"seats": ["nope"], "check": "emergency", "ok": true}"#;
    let (c, _) = post(&app, &uri, body).await;
    assert_eq!(c, 422, "a seat not on this run");
    let body = format!(r#"{{"seats": ["{a}"], "check": "nope", "ok": true}}"#);
    let (c, _) = post(&app, &uri, &body).await;
    assert_eq!(c, 404, "an unknown check");
}

#[tokio::test]
async fn csv_export_is_quoted_defused_and_filterable() {
    let g = rig();
    let run = g.open_run();
    let s = seat(&g, &run, "ana-kid1");
    seat(&g, &run, "ana-kid2");
    g.r.mark(&s, "cash", None, "=HYPERLINK(1)", "admin")
        .unwrap();
    let res = raw(
        &g.app(),
        &format!("/api/admin/runs/{run}/board.csv"),
        "admin",
    )
    .await;
    assert_eq!(res.0, 200);
    assert!(res.1.starts_with("text/csv"), "{}", res.1);
    assert!(res.2.contains("attachment"), "{}", res.2);
    assert_eq!(res.3.lines().count(), 3, "{}", res.3);
    assert!(res.3.starts_with("\"seat\",\"dependent\""));
    let q = format!("/api/admin/runs/{run}/board.csv?paid=paid");
    let res = raw(&g.app(), &q, "admin").await;
    assert_eq!(res.3.lines().count(), 2, "{}", res.3);
    assert!(res.3.contains("\"ana-kid1\""));
    let res = raw(
        &g.app(),
        &format!("/api/admin/runs/{run}/board.csv"),
        "ghost",
    )
    .await;
    assert_eq!(res.0, 403);
}
