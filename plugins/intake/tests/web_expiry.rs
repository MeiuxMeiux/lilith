//! W5-07b booking refusals: an expired or replaced quote cannot book (410), the rules
//! refuse (422), and the bot check, CSRF, body shape and throttle gate the book route.

use crate::web_rig;

use lilith_anansi::Verdict;
use serde_json::{json, Value};
use web_rig::{local, web, DAY};

fn slot(ms: i64) -> Option<Value> {
    Some(json!({ "slot": ms, "_t": "signed-time-token" }))
}

#[tokio::test]
async fn expired_or_replaced_quote_cannot_book() {
    let w = web();
    let (_, t) = w.quoted(1).await;
    w.lib.advance(2 * DAY);
    let (_, v) = w
        .call("GET", &format!("/quote/{t}"), None, false, None)
        .await;
    assert_eq!(
        v["expired"],
        json!(true),
        "expired is shown, marked expired"
    );
    let url = format!("/quote/{t}/book");
    let (code, v) = w
        .call("POST", &url, None, false, slot(local(2026, 11, 25, 10, 0)))
        .await;
    assert_eq!((code, v), (410, json!({ "error": "intake.quote_expired" })));

    let (id, old) = w.quoted(7).await;
    let body =
        json!({ "request": serde_json::to_value(web_rig::request()).unwrap(), "valid_days": 7 });
    let requote = format!("/admin/inquiries/{id}/quote");
    let (code, v) = w
        .call("POST", &requote, Some(web_rig::ADMIN), true, Some(body))
        .await;
    assert_eq!((code, v["rev"].clone()), (200, json!(2)));
    let (_, view) = w
        .call("GET", &format!("/quote/{old}"), None, false, None)
        .await;
    assert_eq!(view["superseded"], json!(true));
    let code = w
        .call(
            "POST",
            &format!("/quote/{old}/book"),
            None,
            false,
            slot(local(2026, 11, 25, 10, 0)),
        )
        .await;
    assert_eq!(code, (410, json!({ "error": "intake.quote_superseded" })));
    assert_eq!(w.count("SELECT COUNT(*) FROM intake_bookings"), 0);
}

#[tokio::test]
async fn rules_bots_and_gates_refuse() {
    let w = web();
    let (_, t) = w.quoted(7).await;
    let url = format!("/quote/{t}/book");
    let cases = [
        (local(2026, 11, 21, 12, 0), "intake.too_soon"),
        (local(2026, 11, 26, 10, 0), "intake.blocked"),
        (local(2026, 11, 24, 18, 0), "intake.outside_hours"),
    ];
    for (at, want) in cases {
        let (code, v) = w.call("POST", &url, None, false, slot(at)).await;
        assert_eq!((code, v), (422, json!({ "error": want })));
    }
    let ok = slot(local(2026, 11, 24, 10, 0));
    *w.fake.verdict.lock().unwrap() = Verdict::Tarpit;
    assert_eq!(w.call("POST", &url, None, false, ok.clone()).await.0, 403);
    *w.fake.verdict.lock().unwrap() = Verdict::Ham;
    assert_eq!(
        w.call("POST", &url, Some(web_rig::MEMBER), false, ok.clone())
            .await
            .0,
        403
    );
    assert_eq!(
        w.call("POST", &url, None, false, Some(json!({ "slot": [1] })))
            .await
            .0,
        400
    );
    *w.fake.budget.lock().unwrap() = 0;
    assert_eq!(w.call("POST", &url, None, false, ok).await.0, 429);
    assert_eq!(w.count("SELECT COUNT(*) FROM intake_bookings"), 0);
}
