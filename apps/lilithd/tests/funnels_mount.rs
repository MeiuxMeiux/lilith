//! F8-07, feature `funnels` (off by default): a fixture visitor goes landing -> capture ->
//! thank-you over HTTP without script; the lead is sealed, the mail opt-in stays queued.
//! Bots store nothing, GPC gets no cookie, admins see masked leads and fixture stats,
//! other roles 403. Zero egress.
#![cfg(all(feature = "funnels", feature = "mail"))]

mod funnels_kit;

use funnels_kit::{count, form, hidden, req, site};
use serde_json::Value;

fn cookie(res: &axum::http::Response<axum::body::Body>) -> Option<String> {
    let c = res.headers().get("set-cookie")?.to_str().ok()?;
    c.split(';').next().map(str::to_owned)
}

#[tokio::test]
async fn disabled_is_404_then_a_visitor_signs_up_without_script() {
    let (r, _, _) = site();
    let p = &r.booted.state.plugins;
    p.disable("funnels").unwrap();
    assert_eq!(
        r.send(req("GET", "/p/funnels/launch", &[], "")).await.0,
        404
    );
    p.enable("funnels").unwrap();
    let (code, res, html) = r.send(req("GET", "/p/funnels/launch", &[], "")).await;
    assert_eq!(code, 200, "{html}");
    assert!(html.contains("<h1>Meet Nocturne</h1>") && !html.contains("<script"));
    let c = cookie(&res).expect("first-party cookie");
    let me = [("cookie", c.as_str())];
    let (code, _, html) = r.send(req("GET", "/p/funnels/launch/1", &me, "")).await;
    assert_eq!(code, 200);
    let fields = hidden(&html);
    assert!(
        fields.iter().any(|(k, _)| k == "_n"),
        "guard fields: {html}"
    );
    crate::rig::clocks::funnels().advance(3_000);
    let body = form(&fields, "night@example.test");
    let (code, res, _) = r.send(req("POST", "/p/funnels/launch/1", &me, &body)).await;
    assert_eq!(code, 303);
    assert_eq!(res.headers()["location"], "/p/funnels/launch/2");
    let (code, _, html) = r.send(req("GET", "/p/funnels/launch/2", &me, "")).await;
    assert!(code == 200 && html.contains("Thank you"));
    assert_eq!(count(&r, "SELECT COUNT(*) FROM funnels_leads"), 1);
    let plain =
        "SELECT COUNT(*) FROM funnels_leads WHERE CAST(email_sealed AS TEXT) LIKE '%night%'";
    assert_eq!(count(&r, plain), 0, "address sealed");
    let q = "SELECT COUNT(*) FROM mail_outbox WHERE status = 'queued' AND attempts = 0 \
             AND idem_key LIKE 'optin:%'";
    assert_eq!(count(&r, q), 1, "opt-in queued, never attempted");
    assert_eq!(
        count(&r, "SELECT COUNT(*) FROM ledger_entries"),
        0,
        "no paid call"
    );
    assert!(
        !r.dir.path().join("fixtures").exists(),
        "no egress replayed"
    );
}

#[tokio::test]
async fn bots_store_nothing_and_gpc_gets_no_cookie() {
    let (r, va, _) = site();
    let body = format!("variant={va}&email=bot%40example.test");
    let (code, _, _) = r.send(req("POST", "/p/funnels/launch/1", &[], &body)).await;
    assert_eq!(code, 303, "same answer as a person");
    assert_eq!(count(&r, "SELECT COUNT(*) FROM funnels_leads"), 0);
    let (code, res, _) = r
        .send(req("GET", "/p/funnels/launch", &[("sec-gpc", "1")], ""))
        .await;
    assert_eq!(code, 200);
    assert!(cookie(&res).is_none());
    let anon = "SELECT COUNT(*) FROM funnels_daily WHERE variant_id = '' AND event = 'view'";
    assert_eq!(count(&r, anon), 1);
}

#[tokio::test]
async fn admin_sees_masked_leads_and_fixture_stats_others_get_403() {
    let (r, _, _) = site();
    // 4 visitors land, 2 reach capture, 1 signs up.
    for i in 0..4 {
        let c = format!("__Host-lilith-fv={i:032x}");
        let me = [("cookie", c.as_str())];
        r.send(req("GET", "/p/funnels/launch", &me, "")).await;
        if i < 2 {
            let (_, _, html) = r.send(req("GET", "/p/funnels/launch/1", &me, "")).await;
            if i == 0 {
                crate::rig::clocks::funnels().advance(3_000);
                let body = form(&hidden(&html), "dawn@example.test");
                r.send(req("POST", "/p/funnels/launch/1", &me, &body)).await;
            }
        }
    }
    let owner = r.owner();
    let (code, _, text) = r
        .call(
            "GET",
            "/p/funnels/admin/launch/stats",
            Some(&owner),
            false,
            None,
        )
        .await;
    assert_eq!(code, 200, "{text}");
    let v: Value = serde_json::from_str(&text).unwrap();
    let views: Vec<i64> = v["data"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["views"].as_i64().unwrap())
        .collect();
    assert_eq!(views, [4, 2, 0]);
    assert_eq!(
        (
            v["data"]["leads"].as_i64(),
            v["data"]["conversion"].as_f64()
        ),
        (Some(1), Some(0.25))
    );
    let (code, _, text) = r
        .call(
            "GET",
            "/p/funnels/admin/launch/leads",
            Some(&owner),
            false,
            None,
        )
        .await;
    assert_eq!(code, 200);
    assert!(
        text.contains("d***@example.test") && !text.contains("dawn@"),
        "{text}"
    );
    let editor = r.editor(&owner);
    for url in [
        "/p/funnels/admin/launch/leads",
        "/p/funnels/admin/launch/stats",
    ] {
        assert_eq!(r.call("GET", url, Some(&editor), false, None).await.0, 403);
        assert_eq!(r.call("GET", url, None, false, None).await.0, 401);
    }
}
