//! F8-08 admin write API: a starter goes live and takes a lead over HTTP; edits, Duplicate
//! as B and lead status. Guards are in web_edit_guard.rs.

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use serde_json::Value;

use crate::it_1::web_kit::{get, post, rt, send, site};

pub fn json(path: &str, body: &str, who: &str) -> Request<Body> {
    Request::post(path)
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-who", who)
        .body(Body::from(body.to_owned()))
        .unwrap()
}

async fn ok(app: &axum::Router, req: Request<Body>) -> Value {
    let (res, body) = send(app, req).await;
    assert_eq!(res.status(), StatusCode::OK, "{body}");
    serde_json::from_str::<Value>(&body).unwrap()["data"].clone()
}

#[test]
fn a_starter_goes_live_and_takes_a_lead() {
    let s = site();
    rt().block_on(async {
        let new = r#"{"starter":"waitlist","slug":"wait","title":""}"#;
        ok(&s.app, json("/admin/index/new", new, "admin")).await;
        let (res, _) = send(&s.app, json("/admin/index/new", new, "admin")).await;
        assert_eq!(res.status(), StatusCode::CONFLICT);
        let bad = r#"{"starter":"nope","slug":"x","title":""}"#;
        let (res, _) = send(&s.app, json("/admin/index/new", bad, "admin")).await;
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
        let (res, _) = send(&s.app, get("/wait", &[])).await;
        assert_eq!(res.status(), StatusCode::NOT_FOUND, "draft is not served");

        let d = ok(&s.app, get("/admin/wait/detail", &[("x-who", "admin")])).await;
        let cap = &d["steps"][1];
        assert_eq!(cap["kind"], "capture");
        let a = cap["variants"][0]["id"].as_str().unwrap().to_owned();
        let words = r#"{"headline":"Hold my seat","text":"t","button":"Go","consent":"I agree."}"#;
        ok(
            &s.app,
            json(&format!("/admin/variant/{a}/copy"), words, "admin"),
        )
        .await;
        let b = ok(
            &s.app,
            json(&format!("/admin/variant/{a}/duplicate"), "", "admin"),
        )
        .await;
        let d = ok(&s.app, get("/admin/wait/detail", &[("x-who", "admin")])).await;
        let vs = &d["steps"][1]["variants"];
        assert_eq!(
            (vs[1]["id"].clone(), vs[1]["label"].as_str()),
            (b["id"].clone(), Some("B"))
        );
        assert_eq!(vs[1]["headline"], "Hold my seat");
        assert_eq!(vs[1]["state"], "draft");

        let l = ok(
            &s.app,
            json("/admin/wait/live", r#"{"live":true}"#, "admin"),
        )
        .await;
        assert_eq!(l["changed"], 4);
        let list = ok(&s.app, get("/admin/index/list", &[("x-who", "admin")])).await;
        let row = list["funnels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["slug"] == "wait")
            .cloned();
        assert_eq!(row.unwrap()["live"], true);
        assert_eq!(list["starters"].as_array().unwrap().len(), 4);

        let c = "__Host-lilith-fv=0123456789abcdef0123456789abcdef";
        let (res, _) = send(&s.app, get("/wait", &[("cookie", c)])).await;
        assert_eq!(res.status(), StatusCode::OK);
        let (_, html) = send(&s.app, get("/wait/1", &[("cookie", c)])).await;
        let v = if html.contains(&b["id"].as_str().unwrap().to_string()) {
            b["id"].as_str().unwrap()
        } else {
            &a
        };
        let form = format!("_t=ok&variant={v}&email=fan%40example.test");
        let (res, _) = send(&s.app, post("/wait/1", &form, &[("cookie", c)])).await;
        assert_eq!(res.status(), StatusCode::SEE_OTHER);
        let leads = ok(&s.app, get("/admin/wait/leads", &[("x-who", "admin")])).await;
        let lead = leads["leads"][0]["id"].as_str().unwrap().to_owned();
        let st = ok(
            &s.app,
            json(
                &format!("/admin/lead/{lead}/status"),
                r#"{"status":"won"}"#,
                "admin",
            ),
        )
        .await;
        assert_eq!(st["status"], "won");
        let (res, _) = send(
            &s.app,
            json(
                &format!("/admin/lead/{lead}/status"),
                r#"{"status":"x"}"#,
                "admin",
            ),
        )
        .await;
        assert_eq!(res.status(), StatusCode::UNPROCESSABLE_ENTITY);
    });
}
