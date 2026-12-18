//! W5-03c on the live app: the owner stocks the catalog through /p/commerce/admin; a
//! guest sees it, carts it and checks out past the Anansi guard (stock reserved, totals
//! from the library's one rounding rule; W5-04c: no email is 422 `email.required`, the
//! given one is frozen); a member with no profile row must post one too (the profile
//! fallback is members_commerce.rs); a member sees only their own orders (another's 404);
//! disabled, every route is a 404 and every row is kept.
#![cfg(feature = "commerce")]

mod commerce_kit;
use crate::rig;

use commerce_kit::{count, guest, guest_cart, member, order_body, rig, seed, BUYER_EMAIL, RATE};
use lilith_pay::Money;
use lilith_plugin_commerce::totals::{compute, Priced};
use rig::parse;
use serde_json::json;

#[tokio::test]
async fn guest_checkout_own_orders_and_disable_keeps_rows() {
    let r = rig();
    let owner = r.owner();
    let (_, v) = seed(&r, &owner, 2500, 3).await;

    let (code, c, _) = guest(&r, "GET", "/p/commerce/catalog", None, None).await;
    assert_eq!(code, 200, "{c}");
    assert_eq!(c["products"][0]["variants"][0]["id"], json!(v));

    let cookie = guest_cart(&r, &v, 2).await;
    let url = "/p/commerce/checkout";
    let mut bare = order_body(&r, Some(&cookie)).await;
    bare.as_object_mut().unwrap().remove("email");
    let (code, e, _) = guest(&r, "POST", url, Some(&cookie), Some(&bare)).await;
    assert_eq!(
        (code, e),
        (422, json!({ "error": "email.required" })),
        "guest needs one"
    );
    let body = order_body(&r, Some(&cookie)).await;
    let (code, o, _) = guest(&r, "POST", url, Some(&cookie), Some(&body)).await;
    assert_eq!(code, 200, "{o}");
    let q = format!(
        "SELECT COUNT(*) FROM commerce_order_emails WHERE order_id = '{}'
         AND email = '{BUYER_EMAIL}' AND source = 'given'",
        o["order"].as_str().unwrap()
    );
    assert_eq!(count(&r, &q), 1, "guest email frozen on the order");
    let line = Priced {
        unit: Money(2500),
        qty: 2,
        rate_bps: RATE,
    };
    let want = compute(&[line], None, Money(0)).unwrap();
    assert_eq!(o["totals"]["total_cents"], json!(want.total.cents()));
    assert_eq!(o["totals"]["tax_cents"], json!(want.tax.cents()));
    let reserved =
        "SELECT COALESCE(SUM(qty), 0) FROM commerce_reservations WHERE status = 'reserved'";
    assert_eq!(count(&r, reserved), 2, "checkout reserved stock");
    let (code, e, _) = guest(&r, "POST", url, Some(&cookie), Some(&body)).await;
    assert_eq!(
        (code, e),
        (403, json!({ "error": "commerce.refused" })),
        "nonce reused"
    );

    // Members: ada orders the last unit; bo sees none of it.
    let ada = member(&r, &owner, "Nocturne Ada", "member");
    let bo = member(&r, &owner, "Nocturne Bo", "member");
    let cart = json!({ "variant": v, "qty": 1 }).to_string();
    let (code, _, text) = r
        .call("POST", "/p/commerce/cart", Some(&ada), true, Some(&cart))
        .await;
    assert_eq!(code, 200, "{text}");
    let mut b = order_body(&r, None).await;
    b.as_object_mut().unwrap().remove("email");
    let b = b.to_string();
    let (code, _, text) = r.call("POST", url, Some(&ada), true, Some(&b)).await;
    let want = (422, r#"{"error":"email.required"}"#);
    assert_eq!((code, text.as_str()), want, "no profile row, no fallback");
    let b = order_body(&r, None).await.to_string();
    let (code, _, text) = r.call("POST", url, Some(&ada), true, Some(&b)).await;
    assert_eq!(code, 200, "{text}");
    let mine = parse(&text)["order"].as_str().unwrap().to_owned();
    let one = format!("/p/commerce/me/orders/{mine}");
    let (code, _, text) = r
        .call("GET", "/p/commerce/me/orders", Some(&ada), false, None)
        .await;
    let list = parse(&text)["orders"].clone();
    assert_eq!((code, list.as_array().unwrap().len()), (200, 1), "{text}");
    assert_eq!(list[0]["order"], json!(mine));
    assert_eq!(r.call("GET", &one, Some(&ada), false, None).await.0, 200);
    assert_eq!(r.call("GET", &one, Some(&bo), false, None).await.0, 404);
    let (_, _, text) = r
        .call("GET", "/p/commerce/me/orders", Some(&bo), false, None)
        .await;
    assert_eq!(parse(&text)["orders"], json!([]));
    assert_eq!(r.call("GET", &one, None, false, None).await.0, 401);

    let rows = "SELECT COUNT(*) FROM commerce_orders";
    let before = count(&r, rows);
    assert!(before >= 2);
    r.booted.state.plugins.disable("commerce").unwrap();
    for url in [
        "/p/commerce/catalog",
        "/p/commerce/ping",
        "/p/commerce/me/orders",
    ] {
        let code = r.call("GET", url, Some(&ada), false, None).await.0;
        assert_eq!(code, 404, "{url}");
    }
    assert_eq!(count(&r, rows), before, "disable never deletes");
}
