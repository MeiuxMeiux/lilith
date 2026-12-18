//! DD-45: the guardian cancel route follows the seat's 48 h policy, not the refund tiers.
//! 47 h out = credit only (one cancel event); 49 h out = refund by default or credit on ask.

mod common;

use common::*;
use lilith_plugin_runs::tx::Ask;
use serde_json::Value;

/// A held, fully paid seat for ana-kid1 with the clock `hours` before the start.
fn paid_at(g: &Rig, hours: i64) -> (String, i64) {
    let run = g.open_run();
    let a = Ask {
        dependent: "ana-kid1".into(),
        ..Ask::default()
    };
    let s = g.r.hold(&run, "ana", &a).unwrap().id;
    g.r.mark(&s, "cash", None, "", "staff").unwrap();
    g.set(g.r.run(&run).unwrap().starts_ms - hours * HOUR);
    let total = g.r.seat(&s).unwrap().total_cents;
    (s, total)
}

async fn cancel(g: &Rig, seat: &str, body: &str) -> (u16, Value) {
    let uri = format!("/api/seats/{seat}/cancel");
    let (c, v) = web::call(&g.app(), "POST", &uri, "ana", body).await;
    (c.as_u16(), v["data"].clone())
}

#[tokio::test]
async fn inside_48h_is_credit_only_with_one_audit_row() {
    let g = rig();
    let (s, total) = paid_at(&g, 47);
    let (c, _) = cancel(&g, &s, r#"{"want": "refund"}"#).await;
    assert_eq!(c, 422, "a refund is not offered inside 48 h");
    assert_eq!(g.r.seat(&s).unwrap().state, "held");
    let (c, v) = cancel(&g, &s, "").await;
    assert_eq!(c, 200);
    assert_eq!(
        (
            v["state"].as_str(),
            v["refund_cents"].as_i64(),
            v["credit_cents"].as_i64()
        ),
        (Some("cancelled"), Some(0), Some(total))
    );
    assert_eq!(g.r.credit_balance("ana").unwrap(), total);
    let ev = g.r.seat_events(&s).unwrap();
    assert_eq!(ev.iter().filter(|e| e.0 == "cancel").count(), 1, "{ev:?}");
}

#[tokio::test]
async fn outside_48h_refunds_by_default_or_credits_on_ask() {
    let g = rig();
    g.r.set_refund_tier(0, 0).unwrap();
    g.r.set_refund_tier(24, 0).unwrap();
    g.r.set_refund_tier(72, 0).unwrap();
    let (s, total) = paid_at(&g, 49);
    let (c, v) = cancel(&g, &s, "").await;
    assert_eq!(c, 200);
    assert_eq!(
        (v["refund_cents"].as_i64(), v["credit_cents"].as_i64()),
        (Some(total), Some(0)),
        "tiers at 0% do not touch the policy refund"
    );
    let g = rig();
    let (s, total) = paid_at(&g, 49);
    let (_, v) = cancel(&g, &s, r#"{"want": "credit"}"#).await;
    assert_eq!(
        (v["refund_cents"].as_i64(), v["credit_cents"].as_i64()),
        (Some(0), Some(total))
    );
    assert_eq!(
        cancel(&g, &s, "").await.0,
        409,
        "a second cancel is refused"
    );
}
