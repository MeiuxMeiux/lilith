//! Each endpoint the admin UI mocks exists with the same JSON shape; refusals are typed.

use crate::rig;

use rig::{parse, rig};

#[tokio::test]
async fn nav_lists_builtin_panels_and_needs_a_session() {
    let r = rig();
    let (code, _, body) = r.call("GET", "/admin/api/nav", None, false, None).await;
    assert_eq!(code, 401);
    assert_eq!(parse(&body)["error"], "sign_in_required");
    let o = r.owner();
    let (code, _, body) = r.call("GET", "/admin/api/nav", Some(&o), false, None).await;
    assert_eq!(code, 200);
    let v = parse(&body);
    assert_eq!(v["product"], "Nocturne");
    let panels = v["panels"].as_array().unwrap();
    let ids: Vec<&str> = panels.iter().map(|p| p["id"].as_str().unwrap()).collect();
    for id in [
        "keys",
        "account",
        "skins",
        "fonts",
        "plugins",
        "plugin-settings",
        "costs",
    ] {
        assert!(ids.contains(&id), "{id} missing from {ids:?}");
    }
    let keys = &panels[0];
    assert_eq!(keys["label"], "Keys & budgets");
    assert_eq!(keys["tag"], "li-admin-keys");
    for p in panels {
        assert_eq!(p["enabled"], true);
        assert_eq!(p["plugin"], "");
        assert!(p["tag"].as_str().unwrap().starts_with("li-"));
        assert!(p["group"].is_string() && p["label"].is_string());
    }
}

#[tokio::test]
async fn plugins_and_packs_shapes() {
    let r = rig();
    let o = r.owner();
    let (code, _, body) = r
        .call("GET", "/admin/api/plugins", Some(&o), false, None)
        .await;
    assert_eq!(code, 200);
    for p in parse(&body)["plugins"].as_array().unwrap() {
        assert!(p["id"].is_string() && p["name"].is_string() && p["version"].is_string());
        assert_eq!(p["enabled"], false, "plugins start disabled");
    }
    let (code, _, body) = r
        .call("GET", "/admin/api/packs", Some(&o), false, None)
        .await;
    assert_eq!((code, parse(&body)["packs"].is_array()), (200, true));
    let on = Some(r#"{"enabled":false}"#);
    let (code, _, _) = r
        .call(
            "PUT",
            "/admin/api/plugins/nocturne-events",
            Some(&o),
            true,
            on,
        )
        .await;
    assert_eq!(code, 404, "unknown plugin");
    let (code, _, _) = r
        .call(
            "POST",
            "/admin/api/plugins/nocturne-events/toggle",
            Some(&o),
            true,
            on,
        )
        .await;
    assert_eq!(code, 404);
    // Pack upload is an install: step-up first, then a 200 envelope.
    let (code, res, _) = r
        .call("POST", "/admin/api/packs", Some(&o), true, Some("zip"))
        .await;
    assert_eq!(code, 401);
    assert!(res.headers()["www-authenticate"]
        .to_str()
        .unwrap()
        .starts_with("StepUp"));
    let s = r.step_up(&o);
    let (code, _, body) = r
        .call("POST", "/admin/api/packs", Some(&s), true, Some("zip"))
        .await;
    assert_eq!(code, 200);
    let v = parse(&body);
    assert!(
        v["rejected"]["reason"].is_string() && v["installed"].is_null(),
        "{v}"
    );
}

#[tokio::test]
async fn vault_routes_mount_under_admin_api_and_refuse_agents() {
    let r = rig();
    let o = r.step_up(&r.owner());
    let (code, _, body) = r
        .call("GET", "/admin/api/vault/secrets", Some(&o), false, None)
        .await;
    assert_eq!(code, 200, "{body}");
    assert!(parse(&body)["secrets"].as_array().unwrap().is_empty());
    let req = axum::http::Request::put("/admin/api/vault/secrets/nocturne/api")
        .header("cookie", o.cookie())
        .header("x-csrf-token", &o.issued.csrf)
        .header("authorization", "Bearer lat_000000000000_00")
        .body(axum::body::Body::from("nocturne-api-key-5e1f0c9a7b3d"))
        .unwrap();
    let (code, _, body) = r.send(req).await;
    assert_eq!(code, 403, "agent token on vault set: {body}");
    let budget = axum::http::Request::put("/admin/api/budgets/nocturne.mail")
        .header("cookie", o.cookie())
        .header("x-csrf-token", &o.issued.csrf)
        .header("authorization", "Bearer lat_000000000000_00")
        .header("content-type", "application/json")
        .body(axum::body::Body::from(r#"{"cap_micros":0}"#))
        .unwrap();
    assert_eq!(r.send(budget).await.0, 403, "agent token on budgets");
}

#[tokio::test]
async fn step_up_begin_returns_challenge_and_options() {
    const BEGIN: &str = "/admin/api/auth/step-up/begin";
    let r = rig();
    let o = r.owner();
    let (code, _, _) = r.call("POST", BEGIN, Some(&o), false, Some("{}")).await;
    assert_eq!(code, 403, "no CSRF");
    let (code, _, body) = r.call("POST", BEGIN, Some(&o), true, Some("{}")).await;
    assert_eq!(code, 200, "{body}");
    let v = parse(&body);
    assert!(v["challenge"].as_str().unwrap().len() >= 26);
    assert!(v["options"]["publicKey"]["challenge"].is_string(), "{v}");
}
