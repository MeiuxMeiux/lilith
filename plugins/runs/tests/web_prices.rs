//! A1-08 routes: the price rules list with on/off (an inactive promo stops applying; coupon
//! codes are never listed). A member gets 403 on each A1-08 route, the policy ones too
//! (their behaviour: `web_policy_admin.rs`).

mod common;

use common::*;
use lilith_plugin_runs::tx::Ask;
use serde_json::Value;

pub(crate) const DRAFT: &str = r#"{"rules": {"cutoff_hours": 48, "early": "refund_or_credit", "late": "credit",
  "no_show": "none", "credit_months": 12}, "text": "Cancel 48 hours ahead for a refund or credit."}"#;

pub(crate) async fn go(
    app: &axum::Router,
    m: &str,
    uri: &str,
    user: &str,
    body: &str,
) -> (u16, Value) {
    let (c, v) = web::call(app, m, uri, user, body).await;
    (c.as_u16(), v)
}

fn hold(g: &Rig, run: &str, dep: &str) -> lilith_plugin_runs::Seat {
    let a = Ask {
        dependent: dep.into(),
        ..Ask::default()
    };
    g.r.hold(run, dep.split('-').next().unwrap(), &a).unwrap()
}

#[tokio::test]
async fn a_member_gets_403_on_each_route() {
    let app = rig().app();
    for (m, uri, body) in [
        ("GET", "/api/admin/policy", ""),
        ("PUT", "/api/admin/policy", DRAFT),
        ("POST", "/api/admin/policy/publish", r#"{"version": 1}"#),
        ("GET", "/api/admin/prices", ""),
        (
            "PUT",
            "/api/admin/promos/seed-launch/active",
            r#"{"on": false}"#,
        ),
        ("PUT", "/api/admin/coupons/x/active", "junk"),
        ("PUT", "/api/admin/addons/x/active", r#"{"on": true}"#),
    ] {
        for who in ["ana", "ghost"] {
            assert_eq!(go(&app, m, uri, who, body).await.0, 403, "{who} {m} {uri}");
        }
        assert_eq!(
            go(&app, m, uri, "", body).await.0,
            401,
            "signed out {m} {uri}"
        );
    }
}

#[tokio::test]
async fn prices_list_and_an_inactive_promo_stops_applying() {
    let g = rig();
    let app = g.app();
    let run = g.open_run();
    let c = r#"{"code": "SPRING-26", "kind": "off", "value": 500, "max_uses": 3}"#;
    assert_eq!(
        go(&app, "POST", "/api/admin/coupons", "admin", c).await.0,
        200
    );
    let a = r#"{"name": "Snack", "mode": "zone", "zones": [["B", 300], ["A", 200]], "cap": 4}"#;
    assert_eq!(
        go(&app, "POST", "/api/admin/addons", "admin", a).await.0,
        200
    );
    let (c, v) = go(&app, "GET", "/api/admin/prices", "admin", "").await;
    assert_eq!(c, 200);
    let d = &v["data"];
    assert_eq!(
        (d["promos"][0]["id"].as_str(), &d["promos"][0]["active"]),
        (Some("seed-launch"), &true.into())
    );
    assert_eq!(
        (&d["coupons"][0]["max_uses"], &d["coupons"][0]["stacks"]),
        (&3.into(), &false.into())
    );
    assert!(
        !v.to_string().contains("SPRING"),
        "a coupon code is never listed: {v}"
    );
    assert_eq!(
        d["addons"][0]["zones"],
        serde_json::json!([["A", 200], ["B", 300]])
    );
    let first = hold(&g, &run, "ana-kid1");
    assert_eq!(first.promo.as_deref(), Some("Launch special"));
    let off = r#"{"on": false}"#;
    assert_eq!(
        go(
            &app,
            "PUT",
            "/api/admin/promos/seed-launch/active",
            "admin",
            off
        )
        .await
        .0,
        200
    );
    let next = hold(&g, &run, "bo-kid1");
    assert_eq!((next.promo, next.price_cents), (None, next.list_cents));
    assert_eq!(
        g.r.seat(&first.id).unwrap().total_cents,
        first.total_cents,
        "held keeps its price"
    );
    let (_, v) = go(&app, "GET", "/api/admin/prices", "admin", "").await;
    assert_eq!(v["data"]["promos"][0]["active"], false);
    assert_eq!(
        go(&app, "PUT", "/api/admin/promos/nope/active", "admin", off)
            .await
            .0,
        404
    );
    assert_eq!(
        go(
            &app,
            "PUT",
            "/api/admin/tables/seed-launch/active",
            "admin",
            off
        )
        .await
        .0,
        404
    );
}
