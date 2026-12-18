//! W5-07b quote links and booking: the token is 128 random bits (only its hash stored,
//! not enumerable), the view shows the frozen quote, two racing books for one slot give
//! one 200 and one 409, an expired or replaced quote cannot book, the rules refuse.

use crate::web_rig;

use serde_json::{json, Value};
use web_rig::{local, req, send, web};

fn slot(ms: i64) -> Option<Value> {
    Some(json!({ "slot": ms, "_t": "signed-time-token" }))
}

#[tokio::test]
async fn token_is_random_hashed_and_not_enumerable() {
    let w = web();
    let (_, a) = w.quoted(7).await;
    let (_, b) = w.quoted(7).await;
    assert_ne!(a, b);
    for t in [&a, &b] {
        assert_eq!(t.len(), 32);
        assert!(t
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
    }
    let raw = format!("SELECT COUNT(*) FROM intake_quote_tokens WHERE hash IN ('{a}', '{b}')");
    assert_eq!(w.count(raw.as_str()), 0, "the raw token is never stored");
    assert_eq!(w.count("SELECT COUNT(*) FROM intake_quote_tokens"), 2);

    let (code, v) = w
        .call("GET", &format!("/quote/{a}"), None, false, None)
        .await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(
        (v["rev"].clone(), v["total_cents"].clone()),
        (json!(1), json!(20900))
    );
    assert_eq!(
        (v["expired"].clone(), v["superseded"].clone()),
        (json!(false), json!(false))
    );
    assert_eq!(v["status"], json!("quoted"));
    assert!(
        v.get("contact").is_none() && !v.to_string().contains("ada@"),
        "no PII"
    );

    let flip = |t: &str| {
        let last = if t.ends_with('0') { '1' } else { '0' };
        format!("{}{last}", &t[..31])
    };
    let upper = a.to_ascii_uppercase();
    for t in [
        flip(&a),
        "0".repeat(32),
        upper,
        a[..31].to_string(),
        format!("{a}0"),
    ] {
        let code = w
            .call("GET", &format!("/quote/{t}"), None, false, None)
            .await
            .0;
        assert_eq!(code, 404, "{t}");
    }
}

#[tokio::test]
async fn book_once_then_conflict() {
    let w = web();
    let (_, t) = w.quoted(7).await;
    let at = local(2026, 11, 24, 10, 0);
    let url = format!("/quote/{t}/book");
    let (code, v) = w.call("POST", &url, None, false, slot(at)).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(
        (v["start_ms"].clone(), v["day"].clone()),
        (json!(at), json!("2026-11-24"))
    );
    let (_, view) = w
        .call("GET", &format!("/quote/{t}"), None, false, None)
        .await;
    assert_eq!(view["status"], json!("booked"));
    assert_eq!(view["booking"]["start_ms"], json!(at));
    let (code, v) = w
        .call("POST", &url, None, false, slot(at + 3_600_000))
        .await;
    assert_eq!((code, v), (409, json!({ "error": "intake.illegal" })));
}

#[test]
fn racing_books_for_one_slot() {
    let w = web();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let tokens = [rt.block_on(w.quoted(7)).1, rt.block_on(w.quoted(7)).1];
    let at = local(2026, 11, 25, 13, 0);
    let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
    let handles: Vec<_> = tokens
        .iter()
        .map(|t| {
            let (app, b) = (w.app.clone(), barrier.clone());
            let r = req(
                "POST",
                &format!("/quote/{t}/book"),
                None,
                false,
                slot(at).as_ref(),
            );
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .build()
                    .unwrap();
                b.wait();
                rt.block_on(send(&app, r))
            })
        })
        .collect();
    let mut out: Vec<(u16, Value)> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    out.sort_by_key(|o| o.0);
    assert_eq!(out[0].0, 200);
    assert_eq!(out[1], (409, json!({ "error": "intake.taken" })));
    assert_eq!(w.count("SELECT COUNT(*) FROM intake_bookings"), 1);
}
