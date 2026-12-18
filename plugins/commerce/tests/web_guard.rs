//! W5-03c guards: a member never sees another member's order (404, same as none);
//! public writes are bot checked, CSRF bound for members and throttled (429).

mod web_rig;

use serde_json::json;
use web_rig::common::tee;
use web_rig::shop::{guest, guest_cart, order_body};
use web_rig::{m, web, As, ALICE, BOB};

#[tokio::test]
async fn members_see_only_their_own_orders() {
    let w = web();
    let (_, v) = tee(&w.lib, 5);
    let body = json!({ "variant": v.to_string(), "qty": 1 });
    assert_eq!(w.call("POST", "/cart", m(ALICE), Some(body)).await.0, 200);
    let (code, o, _) = w
        .call(
            "POST",
            "/checkout",
            m(ALICE),
            Some(order_body("pickup", None)),
        )
        .await;
    assert_eq!(code, 200);
    let id = o["order"].as_str().unwrap();
    let url = format!("/me/orders/{id}");
    assert_eq!(w.call("GET", &url, m(ALICE), None).await.0, 200);
    let (code, e, _) = w.call("GET", &url, m(BOB), None).await;
    assert_eq!((code, e), (404, json!({ "error": "commerce.unknown" })));
    let (_, list, _) = w.call("GET", "/me/orders", m(BOB), None).await;
    assert_eq!(list["orders"], json!([]));
    assert_eq!(
        w.call("GET", "/me/orders", As::default(), None).await.0,
        401
    );
}

#[tokio::test]
async fn public_writes_are_throttled_bot_checked_and_csrf_bound() {
    let w = web();
    let (_, v) = tee(&w.lib, 5);
    let cookie = guest_cart(&w, &v.to_string(), 1).await;
    let mut trap = order_body("pickup", None);
    trap["website"] = json!("http://spam.invalid");
    let (code, e, _) = w
        .call("POST", "/checkout", guest(&cookie), Some(trap))
        .await;
    assert_eq!((code, e), (403, json!({ "error": "commerce.refused" })));
    let no_csrf = As {
        who: Some(ALICE),
        ..As::default()
    };
    let body = json!({ "variant": v.to_string(), "qty": 1 });
    assert_eq!(
        w.call("POST", "/cart", no_csrf, Some(body.clone())).await.0,
        403
    );
    w.fake
        .limited
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let (code, _, head) = w.call("POST", "/cart", m(ALICE), Some(body)).await;
    assert_eq!(
        (code, head.get("retry-after").unwrap().to_str().unwrap()),
        (429, "2")
    );
    assert_eq!(w.lib.shop.level(v).unwrap().reserved, 0);
}
