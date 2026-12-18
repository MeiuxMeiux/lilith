//! F8-07 admin read API: stats with conversion math on a fixture, leads masked, the live
//! permission per handler (member 403, no session 401).

use axum::http::StatusCode;
use serde_json::Value;

use crate::it_1::web_kit::{get, post, rt, send, site};

#[test]
fn stats_match_the_fixture_and_leads_are_masked() {
    let s = site();
    rt().block_on(async {
        // 8 visitors land, 4 reach capture, 2 sign up (one GPC), 2 see thank-you.
        for i in 0..8 {
            let c = format!("__Host-lilith-fv={i:032x}");
            send(&s.app, get("/launch", &[("cookie", &c)])).await;
            if i < 4 {
                let (_, html) = send(&s.app, get("/launch/1", &[("cookie", &c)])).await;
                let v = if html.contains("Join A") {
                    &s.vars.1
                } else {
                    &s.vars.2
                };
                if i < 2 {
                    let form = format!("_t=ok&variant={v}&email=n{i}%40example.test");
                    let gpc = if i == 1 {
                        ("sec-gpc", "1")
                    } else {
                        ("x-none", "0")
                    };
                    send(&s.app, post("/launch/1", &form, &[("cookie", &c), gpc])).await;
                    send(&s.app, get("/launch/2", &[("cookie", &c)])).await;
                }
            }
        }
        let (res, body) = send(&s.app, get("/admin/launch/stats", &[("x-who", "admin")])).await;
        assert_eq!(res.status(), StatusCode::OK, "{body}");
        let v: Value = serde_json::from_str(&body).unwrap();
        let d = &v["data"];
        let views: Vec<i64> = d["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["views"].as_i64().unwrap())
            .collect();
        assert_eq!(views, [8, 4, 2]);
        assert_eq!(d["leads"], 2);
        assert_eq!(d["conversion"], 0.25);
        assert_eq!(d["steps"][1]["rate"], 0.5);
        assert_eq!(d["steps"][1]["reach"], 0.5);
        let by: i64 = d["steps"][1]["variants"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|t| t["id"] != "")
            .map(|t| t["leads"].as_i64().unwrap())
            .sum();
        assert_eq!(by, 1, "the GPC lead counts only in the anonymous total");
        let (res, body) = send(&s.app, get("/admin/launch/leads", &[("x-who", "admin")])).await;
        assert_eq!(res.status(), StatusCode::OK);
        assert!(body.contains("n***@example.test") && !body.contains("n0@example.test"));
    });
}

#[test]
fn members_get_403_and_no_session_401() {
    let s = site();
    rt().block_on(async {
        for p in ["/admin/launch/stats", "/admin/launch/leads"] {
            let (res, _) = send(&s.app, get(p, &[("x-who", "member")])).await;
            assert_eq!(res.status(), StatusCode::FORBIDDEN);
            let (res, _) = send(&s.app, get(p, &[])).await;
            assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
        }
        let (res, _) = send(&s.app, get("/admin/nothing/stats", &[("x-who", "admin")])).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND);
    });
}
