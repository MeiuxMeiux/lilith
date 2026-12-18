//! W5-03c money routes: payment status and refunds need `commerce.finance` plus a fresh
//! step-up (403 `step_up` without one); with it the refund moves payment and order
//! together and is audited. Fulfil-only staff never reach money.

mod web_rig;

use serde_json::json;
use web_rig::common::tee;
use web_rig::shop::{guest, guest_cart, order_body};
use web_rig::{m, web, As, ADMIN};

fn admin(step: bool) -> As<'static> {
    As { step, ..m(ADMIN) }
}

#[tokio::test]
async fn refund_needs_fresh_step_up_then_audits() {
    let w = web();
    let (_, v) = tee(&w.lib, 3);
    let cookie = guest_cart(&w, &v.to_string(), 1).await;
    let (code, o, _) = w
        .call(
            "POST",
            "/checkout",
            guest(&cookie),
            Some(order_body("pickup", None)),
        )
        .await;
    assert_eq!(code, 200, "{o}");
    let id = o["order"].as_str().unwrap();
    let pay = format!("/admin/orders/{id}/payment");
    for to in ["authorized", "captured"] {
        let (code, e, _) = w
            .call("POST", &pay, admin(false), Some(json!({ "to": to })))
            .await;
        assert_eq!((code, e), (403, json!({ "error": "step_up" })));
        let (code, r, _) = w
            .call("POST", &pay, admin(true), Some(json!({ "to": to })))
            .await;
        assert_eq!(code, 200, "{to}: {r}");
    }
    let act = format!("/admin/orders/{id}/act");
    for a in ["pay", "cancel"] {
        let (code, r, _) = w
            .call("POST", &act, admin(false), Some(json!({ "action": a })))
            .await;
        assert_eq!(code, 200, "{a}: {r}");
    }
    let refund = format!("/admin/orders/{id}/refund");
    let why = || Some(json!({ "reason": "customer request" }));
    let (code, e, _) = w.call("POST", &refund, admin(false), why()).await;
    assert_eq!((code, e), (403, json!({ "error": "step_up" })));
    assert!(!w.audits().contains(&"commerce.order.refund".to_owned()));
    let (code, r, _) = w.call("POST", &refund, admin(true), why()).await;
    assert_eq!(code, 200, "{r}");
    assert_eq!(
        r["result"],
        json!({ "state": "refunded", "pay": "refunded" })
    );
    let last = w.fake.audit.lock().unwrap().last().cloned().unwrap();
    assert_eq!(
        (last.0.as_str(), last.1.as_str(), last.2.as_str()),
        (ADMIN, "commerce.order.refund", id)
    );
    let (code, _, _) = w.call("POST", &refund, admin(true), why()).await;
    assert_eq!(code, 409, "a refund happens once");
}

#[tokio::test]
async fn money_routes_refuse_everyone_but_finance() {
    let w = web();
    let id = lilith_store::Ulid::new();
    for who in [web_rig::EDITOR, web_rig::SUPPORT, web_rig::ALICE] {
        let a = As {
            step: true,
            ..m(who)
        };
        for (url, body) in [
            (
                format!("/admin/orders/{id}/refund"),
                json!({ "reason": "x" }),
            ),
            (
                format!("/admin/orders/{id}/payment"),
                json!({ "to": "captured" }),
            ),
        ] {
            assert_eq!(
                w.call("POST", &url, a, Some(body)).await.0,
                403,
                "{who} {url}"
            );
        }
    }
}
