//! W5-03c staff routes on the live app: catalog writes are 403 for member and support
//! and 403 without CSRF; money moves need `commerce.finance` and a fresh step-up (403
//! `step_up` without it); with it the refund is 200 and lands on the kernel audit chain.
#![cfg(feature = "commerce")]

mod commerce_kit;

use commerce_kit::{count, guest, guest_cart, member, order_body, rig, seed, staff};
use serde_json::json;

#[tokio::test]
async fn staff_gates_csrf_and_refund_step_up_audit() {
    let r = rig();
    let owner = r.owner();
    let (p, v) = seed(&r, &owner, 1200, 2).await;

    let ada = member(&r, &owner, "Nocturne Ada", "member");
    let sup = member(&r, &owner, "Nocturne Help", "support");
    let edit = json!({ "title": "Nocturne Tee", "category": "apparel",
        "tax_group": "standard", "active": false })
    .to_string();
    let url = format!("/p/commerce/admin/products/{p}");
    for who in [&ada, &sup] {
        let code = r.call("POST", &url, Some(who), true, Some(&edit)).await.0;
        assert_eq!(code, 403, "role must not edit the catalog");
    }
    assert_eq!(
        r.call("POST", &url, Some(&owner), false, Some(&edit))
            .await
            .0,
        403
    );
    assert_eq!(r.call("POST", &url, None, true, Some(&edit)).await.0, 401);

    let cookie = guest_cart(&r, &v, 1).await;
    let body = order_body(&r, Some(&cookie)).await;
    let (code, o, _) = guest(
        &r,
        "POST",
        "/p/commerce/checkout",
        Some(&cookie),
        Some(&body),
    )
    .await;
    assert_eq!(code, 200, "{o}");
    let id = o["order"].as_str().unwrap().to_owned();

    let pay = format!("/p/commerce/admin/orders/{id}/payment");
    let refund = format!("/p/commerce/admin/orders/{id}/refund");
    let why = json!({ "reason": "customer request" }).to_string();
    for who in [&ada, &sup] {
        let w = r.step_up(who);
        assert_eq!(
            r.call("POST", &refund, Some(&w), true, Some(&why)).await.0,
            403
        );
    }
    let cap = json!({ "to": "authorized" }).to_string();
    let (code, _, text) = r.call("POST", &pay, Some(&owner), true, Some(&cap)).await;
    assert_eq!((code, text.as_str()), (403, r#"{"error":"step_up"}"#));

    let up = r.step_up(&owner); // rotates: `owner` is gone; `plain` is a second session
    let plain = r.who(owner.user);
    for to in ["authorized", "captured"] {
        staff(&r, &up, &pay, &json!({ "to": to })).await;
    }
    let act = format!("/p/commerce/admin/orders/{id}/act");
    for a in ["pay", "cancel"] {
        staff(&r, &plain, &act, &json!({ "action": a })).await;
    }
    let audited = "SELECT COUNT(*) FROM audit_log WHERE action = 'commerce.order.refund'";
    let (code, _, text) = r
        .call("POST", &refund, Some(&plain), true, Some(&why))
        .await;
    assert_eq!((code, text.as_str()), (403, r#"{"error":"step_up"}"#));
    assert_eq!(count(&r, audited), 0);
    let done = staff(&r, &up, &refund, &json!({ "reason": "customer request" })).await;
    assert_eq!(
        done["result"],
        json!({ "state": "refunded", "pay": "refunded" })
    );
    assert_eq!(count(&r, audited), 1, "refund on the kernel audit chain");
}
