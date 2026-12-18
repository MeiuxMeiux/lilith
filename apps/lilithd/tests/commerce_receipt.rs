//! W5-04b guest receipts: a captured guest order relays exactly one queued receipt row
//! to the checkout email (W5-04c); a duplicate relay pass or a later write adds nothing;
//! a refund adds one queued refund row. Mail disabled = no row and
//! the order still moves. No egress: nothing drains here.
#![cfg(all(feature = "commerce", feature = "mail"))]

mod commerce_kit;
use crate::rig;

use commerce_kit::{guest, guest_cart, order_body, rig, seed, staff};
use rig::Rig;
use serde_json::json;

type Row = (String, String, String, Option<String>);

fn outbox(r: &Rig) -> Vec<Row> {
    let q = "SELECT idem_key, status, stream, last_error FROM mail_outbox ORDER BY id";
    r.booted.state.store.read(|c| c.all(q, [])).unwrap()
}

/// A placed guest order of one tee at `cents`; returns its id.
async fn guest_order(r: &Rig, owner: &rig::Who) -> String {
    let (_, v) = seed(r, owner, 1200, 3).await;
    let cookie = guest_cart(r, &v, 1).await;
    let body = order_body(r, Some(&cookie)).await;
    let url = "/p/commerce/checkout";
    let (code, o, _) = guest(r, "POST", url, Some(&cookie), Some(&body)).await;
    assert_eq!(code, 200, "{o}");
    o["order"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn guest_paid_and_refund_queue_one_row_each() {
    let r = rig();
    r.booted.state.plugins.enable("mail").unwrap();
    let owner = r.owner();
    let id = guest_order(&r, &owner).await;
    assert!(outbox(&r).is_empty(), "pending is not due a receipt");

    let up = r.step_up(&owner);
    let one = format!("/p/commerce/admin/orders/{id}");
    let pay = format!("{one}/payment");
    for to in ["authorized", "captured"] {
        staff(&r, &up, &pay, &json!({ "to": to })).await;
    }
    let paid = format!("commerce-receipt:{id}:paid");
    let rows = outbox(&r);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(
        rows[0],
        (paid.clone(), "queued".into(), "transactional".into(), None)
    );

    // A later write (act pay) and a fresh relay over every event add nothing.
    for a in ["pay", "cancel"] {
        staff(&r, &up, &format!("{one}/act"), &json!({ "action": a })).await;
    }
    assert_eq!(outbox(&r).len(), 1, "duplicate paid never sends twice");

    staff(
        &r,
        &up,
        &format!("{one}/refund"),
        &json!({ "reason": "customer request" }),
    )
    .await;
    let rows = outbox(&r);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[1].0, format!("commerce-receipt:{id}:refund"));
    assert_eq!(rows[1].1, "queued");
    let sent = "SELECT COUNT(*) FROM mail_outbox WHERE status IN ('sending', 'sent')";
    assert_eq!(
        commerce_kit::count(&r, sent),
        0,
        "nothing drains: no egress"
    );
}

#[tokio::test]
async fn mail_disabled_means_no_row_and_the_order_still_moves() {
    let r = rig();
    let st = &r.booted.state;
    st.plugins.enable("mail").unwrap();
    st.plugins.disable("mail").unwrap();
    let owner = r.owner();
    let id = guest_order(&r, &owner).await;
    let up = r.step_up(&owner);
    let pay = format!("/p/commerce/admin/orders/{id}/payment");
    for to in ["authorized", "captured"] {
        let v = staff(&r, &up, &pay, &json!({ "to": to })).await;
        assert_eq!(v["result"]["pay"], to);
    }
    assert!(outbox(&r).is_empty(), "mail off: no receipt row");
    let q = format!(
        "SELECT COUNT(*) FROM commerce_orders WHERE id = '{id}' AND pay_status = 'captured'"
    );
    assert_eq!(commerce_kit::count(&r, &q), 1, "order unaffected");
}
