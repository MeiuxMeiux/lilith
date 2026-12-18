//! F8-08 admin write API guards: permission before body (403, never 400/422), no session
//! 401, and no new admin path falls under a public manifest pattern.

use axum::body::Body;
use axum::http::{Request, StatusCode};

use crate::it_1::web_edit::json;
use crate::it_1::web_kit::{get, rt, send, site};

#[test]
fn permission_comes_before_the_body() {
    let s = site();
    rt().block_on(async {
        for path in [
            "/admin/index/new",
            "/admin/launch/live",
            "/admin/variant/x/copy",
            "/admin/lead/x/status",
        ] {
            let (res, _) = send(&s.app, json(path, "not json", "member")).await;
            assert_eq!(res.status(), StatusCode::FORBIDDEN, "{path}");
            let req = Request::post(path).body(Body::from("not json")).unwrap();
            assert_eq!(
                send(&s.app, req).await.0.status(),
                StatusCode::UNAUTHORIZED,
                "{path}"
            );
        }
        let (res, _) = send(&s.app, get("/admin/index/list", &[("x-who", "member")])).await;
        assert_eq!(res.status(), StatusCode::FORBIDDEN);
    });
}

#[test]
fn no_admin_path_matches_a_public_pattern() {
    let m: toml::Value = toml::from_str(include_str!("../plugin.toml")).unwrap();
    let public: Vec<&str> = m["routes"]["public"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| v.as_str())
        .collect();
    let fits = |pat: &str, path: &str| {
        let (a, b): (Vec<_>, Vec<_>) = (pat.split('/').collect(), path.split('/').collect());
        a.len() == b.len() && a.iter().zip(&b).all(|(p, s)| p.starts_with('{') || p == s)
    };
    for path in [
        "GET /admin/index/list",
        "POST /admin/index/new",
        "GET /admin/x/detail",
        "POST /admin/x/live",
        "POST /admin/variant/x/copy",
        "POST /admin/variant/x/duplicate",
        "POST /admin/lead/x/status",
    ] {
        let (m1, p1) = path.split_once(' ').unwrap();
        for pubr in &public {
            let (m2, p2) = pubr.split_once(' ').unwrap();
            assert!(
                !(m1 == m2 && fits(p2, p1)),
                "{path} falls under public {pubr}"
            );
        }
    }
}
