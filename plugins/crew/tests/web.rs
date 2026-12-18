//! CREW-COV-1: the `/p/crew/api/*` routes. Every route answers 401 without a session and
//! 403 without its permission (reads need `crew.view`, writes `crew.manage`), and a
//! refused write changes nothing. Errors keep the panel's shape: 422 invalid, 404
//! unknown, 409 `not_assignable` with `why`; every answer is `no-store`.

mod web_rig;

use serde_json::{json, Value};
use web_rig::App;

fn routes(member: &str) -> Vec<(&'static str, String, Value, bool)> {
    vec![
        ("GET", "/api/roster".into(), Value::Null, false),
        ("GET", "/api/runs".into(), Value::Null, false),
        (
            "POST",
            "/api/members".into(),
            json!({"name": "Nocturne Eve", "tier": "adult"}),
            true,
        ),
        (
            "POST",
            format!("/api/members/{member}/certs"),
            json!({"kind": "background", "expires": "2027-06-01"}),
            true,
        ),
        (
            "POST",
            "/api/runs/sun/crew".into(),
            json!({"member": member, "role": "lead"}),
            true,
        ),
        (
            "DELETE",
            format!("/api/runs/sun/crew/{member}"),
            Value::Null,
            true,
        ),
    ]
}

#[tokio::test]
async fn every_route_denies_without_session_or_permission_and_writes_nothing() {
    let a = App::new();
    a.1.run("sun", "2026-12-13", None, 0);
    let m = a.1.adult("Ada", "2027-06-01");
    let before = a.1.r.view().unwrap();
    for (method, path, body, write) in routes(&m) {
        let (c, v) = a.call(method, &path, None, body.clone()).await;
        assert_eq!(
            (c, &v["error"]),
            (401, &json!("sign_in")),
            "{method} {path}"
        );
        let (c, v) = a.call(method, &path, Some("nobody"), body.clone()).await;
        assert_eq!(
            (c, &v["error"]),
            (403, &json!("forbidden")),
            "{method} {path}"
        );
        let (c, _) = a.call(method, &path, Some("eye"), body).await;
        assert_eq!(
            c,
            if write { 403 } else { 200 },
            "view-only {method} {path}"
        );
    }
    let after = a.1.r.view().unwrap();
    assert_eq!(after.members, before.members, "no refused write landed");
    assert!(a.1.r.runs_view().unwrap()[0].crew.is_empty());
}

#[tokio::test]
async fn a_manager_runs_the_panel_flow_and_errors_keep_their_shape() {
    let a = App::new();
    a.1.run("sun", "2026-12-13", Some(24), 0);
    let boss = Some("boss");
    let (c, m) = a
        .call(
            "POST",
            "/api/members",
            boss,
            json!({"name": "Ada", "tier": "adult"}),
        )
        .await;
    assert_eq!(c, 200, "{m}");
    let id = m["id"].as_str().unwrap().to_owned();
    let put = json!({"member": id, "role": "lead"});
    let (c, v) = a
        .call("POST", "/api/runs/sun/crew", boss, put.clone())
        .await;
    assert_eq!((c, &v["error"]), (409, &json!("not_assignable")), "{v}");
    assert!(v["why"].as_str().is_some_and(|w| !w.is_empty()), "{v}");
    let cert = json!({"kind": "background", "expires": "2027-06-01"});
    let (c, _) = a
        .call(
            "POST",
            &format!("/api/members/{id}/certs"),
            boss,
            cert.clone(),
        )
        .await;
    assert_eq!(c, 200);
    let (c, v) = a.call("POST", "/api/runs/sun/crew", boss, put).await;
    assert_eq!(
        (c, v["crew"].as_array().map(Vec::len)),
        (200, Some(1)),
        "{v}"
    );
    let (c, v) = a.call("GET", "/api/runs", boss, Value::Null).await;
    assert_eq!((c, &v["runs"][0]["fit_adults"]), (200, &json!(1)), "{v}");
    let (c, v) = a.call("GET", "/api/roster", boss, Value::Null).await;
    assert_eq!((c, &v["members"][0]["name"]), (200, &json!("Ada")), "{v}");

    let bad = json!({"name": "Bo", "tier": "elder"});
    let (c, v) = a.call("POST", "/api/members", boss, bad).await;
    assert_eq!((c, &v["error"]), (422, &json!("invalid")), "{v}");
    let (c, v) = a.call("POST", "/api/members/nope/certs", boss, cert).await;
    assert_eq!((c, &v["error"]), (404, &json!("not_found")), "{v}");
    let (c, _) = a
        .call(
            "DELETE",
            &format!("/api/runs/sun/crew/{id}"),
            boss,
            Value::Null,
        )
        .await;
    assert_eq!(c, 200);
    let (c, v) = a
        .call(
            "DELETE",
            &format!("/api/runs/sun/crew/{id}"),
            boss,
            Value::Null,
        )
        .await;
    assert_eq!((c, &v["error"]), (404, &json!("not_found")), "{v}");
}
