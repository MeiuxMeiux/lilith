//! W5-03c shop routes: the catalog hides inactive rows (ETag/304); a guest cart gets a
//! cookie and totals that match the library's one rounding rule; unknown and expired
//! coupons get the same neutral error; checkout reserves stock and two racing checkouts
//! for the last unit have one winner.

mod web_rig;

use lilith_pay::Money;
use lilith_plugin_commerce::totals::{compute, Priced};
use lilith_plugin_commerce::{CouponKind, CouponSpec};
use serde_json::json;
use web_rig::common::{prod, tee, var, NOW};
use web_rig::shop::{guest, guest_cart, order_body};
use web_rig::{web, As, RATE};

#[tokio::test]
async fn catalog_hides_inactive_and_answers_304() {
    let w = web();
    let (p, v) = tee(&w.lib, 3);
    let mut off = var("L", 2700);
    off.active = false;
    w.lib.shop.add_variant(p, "NOC-TEE-L", &off).unwrap();
    let mut hidden = prod("Nocturne Draft");
    hidden.active = false;
    let h = w.lib.shop.add_product("nocturne-draft", &hidden).unwrap();
    w.lib
        .shop
        .add_variant(h, "NOC-DRAFT", &var("M", 100))
        .unwrap();
    let (code, c, head) = w.call("GET", "/catalog", As::default(), None).await;
    assert_eq!(code, 200);
    let ps = c["products"].as_array().unwrap();
    assert_eq!(ps.len(), 1, "inactive product hidden");
    assert_eq!(
        ps[0]["variants"].as_array().unwrap().len(),
        1,
        "inactive variant hidden"
    );
    assert_eq!(ps[0]["variants"][0]["id"], json!(v.to_string()));
    let tag = head.get("etag").unwrap().to_str().unwrap().to_owned();
    let req = axum::http::Request::get("/catalog").header("if-none-match", &tag);
    let res =
        tower::ServiceExt::oneshot(w.app.clone(), req.body(axum::body::Body::empty()).unwrap());
    assert_eq!(res.await.unwrap().status().as_u16(), 304);
}

#[tokio::test]
async fn guest_cart_and_checkout_totals_match_the_library() {
    let w = web();
    let (_, v) = tee(&w.lib, 5);
    let cookie = guest_cart(&w, &v.to_string(), 2).await;
    let (code, c, _) = w.call("GET", "/cart", guest(&cookie), None).await;
    assert_eq!((code, c["subtotal_cents"].clone()), (200, json!(5000)));
    let (code, o, _) = w
        .call(
            "POST",
            "/checkout",
            guest(&cookie),
            Some(order_body("shipping_manual", None)),
        )
        .await;
    assert_eq!(code, 200, "{o}");
    let want = compute(
        &[Priced {
            unit: Money(2500),
            qty: 2,
            rate_bps: RATE,
        }],
        None,
        Money(600),
    )
    .unwrap();
    assert_eq!(o["totals"]["total_cents"], json!(want.total.cents()));
    assert_eq!(o["totals"]["tax_cents"], json!(want.tax.cents()));
    assert_eq!(
        w.lib.shop.level(v).unwrap().reserved,
        2,
        "checkout reserved stock"
    );
}

#[tokio::test]
async fn unknown_and_expired_coupons_share_one_error() {
    let w = web();
    let (_, v) = tee(&w.lib, 5);
    let spec = CouponSpec {
        kind: CouponKind::PctBps(1000),
        min_subtotal: Money(0),
        starts_ms: NOW - 10,
        ends_ms: Some(NOW - 1),
        max_uses: None,
        per_member_uses: None,
    };
    w.lib.shop.add_coupon("nocturne-old", &spec).unwrap();
    let cookie = guest_cart(&w, &v.to_string(), 1).await;
    let mut seen = Vec::new();
    for code in ["nocturne-old", "nocturne-nope"] {
        let (s, e, _) = w
            .call(
                "POST",
                "/cart/coupon",
                guest(&cookie),
                Some(json!({ "code": code })),
            )
            .await;
        seen.push((s, e));
        let (s, e, _) = w
            .call(
                "POST",
                "/checkout",
                guest(&cookie),
                Some(order_body("pickup", Some(code))),
            )
            .await;
        seen.push((s, e));
    }
    let neutral = (422, json!({ "error": "commerce.coupon.invalid" }));
    assert!(seen.iter().all(|x| *x == neutral), "{seen:?}");
    assert_eq!(w.lib.shop.level(v).unwrap().reserved, 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn racing_checkouts_for_the_last_unit_have_one_winner() {
    let w = web();
    let (_, v) = tee(&w.lib, 1);
    let a = guest_cart(&w, &v.to_string(), 1).await;
    let b = guest_cart(&w, &v.to_string(), 1).await;
    let body = || Some(order_body("pickup", None));
    let (ra, rb) = tokio::join!(
        w.call("POST", "/checkout", guest(&a), body()),
        w.call("POST", "/checkout", guest(&b), body())
    );
    let mut codes = [ra.0, rb.0];
    codes.sort_unstable();
    assert_eq!(codes, [200, 409]);
    assert_eq!(w.lib.shop.level(v).unwrap().available, 0);
}
