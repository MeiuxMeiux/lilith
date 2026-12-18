//! W5-04a staff reads behind the admin spaces: order list/detail need commerce.fulfil
//! or commerce.finance (401 signed out, 403 member/support), the finance view needs
//! commerce.finance; money is integer cents; a refund shows up in the finance view.
#![cfg(feature = "commerce")]

mod commerce_kit;
use crate::rig;

use commerce_kit::{guest, guest_cart, member, order_body, rig, seed, staff};
use lilith_auth::rbac;
use lilithd::audit::ChainHook;
use rig::parse;
use serde_json::json;

#[tokio::test]
async fn staff_reads_are_gated_and_show_cents_and_refunds() {
    let r = rig();
    let owner = r.owner();
    let (_, v) = seed(&r, &owner, 1200, 2).await;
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

    let ada = member(&r, &owner, "Nocturne Ada", "member");
    let sup = member(&r, &owner, "Nocturne Help", "support");
    let st = &r.booted.state;
    let picker = rbac::in_tx(&st.store, |c| {
        rbac::create_role(c, &ChainHook, owner.user, "picker", &["commerce.fulfil"])?;
        rbac::create_user(c, &ChainHook, owner.user, "Nocturne Picker", "picker")
    })
    .unwrap();
    let picker = r.who(picker);
    let list = "/p/commerce/admin/orders";
    let one = format!("{list}/{id}");
    let fin = "/p/commerce/admin/finance";
    for url in [list, one.as_str(), fin] {
        assert_eq!(r.call("GET", url, None, false, None).await.0, 401, "{url}");
        for who in [&ada, &sup] {
            assert_eq!(
                r.call("GET", url, Some(who), false, None).await.0,
                403,
                "{url}"
            );
        }
    }
    assert_eq!(r.call("GET", fin, Some(&picker), false, None).await.0, 403);
    let (code, _, text) = r.call("GET", list, Some(&picker), false, None).await;
    assert_eq!(code, 200, "{text}");
    let rows = parse(&text)["orders"].as_array().unwrap().clone();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["order"], id.as_str());
    assert!(rows[0]["totals"]["total_cents"].is_i64());
    assert!(rows[0]["created_ms"].is_i64());
    let q = |s: &str| format!("{list}?state={s}");
    let n = |t: &str| parse(t)["orders"].as_array().unwrap().len();
    let (_, _, t) = r
        .call("GET", &q("placed"), Some(&picker), false, None)
        .await;
    assert_eq!(n(&t), 1);
    let (_, _, t) = r.call("GET", &q("paid"), Some(&picker), false, None).await;
    assert_eq!(n(&t), 0);
    for bad in ["draft", "nope"] {
        assert_eq!(
            r.call("GET", &q(bad), Some(&picker), false, None).await.0,
            422
        );
    }
    let gone = format!("{list}/01J0000000000000000000NOPE");
    assert_eq!(r.call("GET", &gone, Some(&owner), false, None).await.0, 404);

    let up = r.step_up(&owner);
    let pay = format!("{one}/payment");
    for to in ["authorized", "captured"] {
        staff(&r, &up, &pay, &json!({ "to": to })).await;
    }
    for a in ["pay", "cancel"] {
        staff(&r, &up, &format!("{one}/act"), &json!({ "action": a })).await;
    }
    staff(
        &r,
        &up,
        &format!("{one}/refund"),
        &json!({ "reason": "customer request" }),
    )
    .await;

    let (code, _, t) = r.call("GET", &one, Some(&up), false, None).await;
    assert_eq!(code, 200, "{t}");
    let d = parse(&t);
    assert_eq!(
        (d["state"].as_str(), d["pay"].as_str()),
        (Some("refunded"), Some("refunded"))
    );
    assert!(d["events"].as_array().unwrap().len() >= 5, "{d}");
    let (code, _, t) = r.call("GET", fin, Some(&up), false, None).await;
    assert_eq!(code, 200, "{t}");
    let f = parse(&t);
    assert_eq!(f["payments"][0]["order"], id.as_str());
    assert_eq!(f["refunds"][0]["order"], id.as_str());
    assert_eq!(f["refunds"][0]["total_cents"], d["totals"]["total_cents"]);
}
