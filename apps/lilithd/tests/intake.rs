//! W5-07c on the live app: a stranger's inquiry passes the real Anansi guard (202; a
//! held or trapped one is stored as spam, still 202); the kernel bucket answers 429
//! after its burst; free slots follow settings saved at runtime; two racing bookings of
//! one slot give one 200 and one 409; disabled, every route 404s and the rows stay.
#![cfg(feature = "intake")]

mod intake_kit;
use crate::rig;

use axum::body::Body;
use axum::http::Request;
use intake_kit::HOUR;
use intake_kit::{count, form, guest, inquire, newest, quote_body, ready, rig, rules, save_rules};
use lilithd::wire::{intake::PUBLIC_LIMIT, now_ms};
use rig::{parse, Rig, Who};
use serde_json::{json, Value};

const ROWS: &str = "SELECT COUNT(*) FROM intake_inquiries";

#[tokio::test]
async fn inquiry_202_bot_held_is_spam_and_disable_keeps_rows() {
    let (r, _owner) = ready().await;
    assert_eq!(
        inquire(&r, "A calm Nocturne setup for two desks").await,
        202
    );
    assert_eq!(newest(&r).1, "new");

    let links = "https://a.example https://b.example https://c.example \
                 https://d.example https://e.example https://f.example";
    assert_eq!(inquire(&r, links).await, 202, "held looks accepted");
    assert_eq!(newest(&r).1, "spam", "Anansi hold -> stored as spam");

    let mut trap = form(&r, "inquiry").await;
    trap["website"] = json!("https://nocturne.example");
    trap["contact"] = json!("bot@nocturne.example");
    trap["need"] = json!("Nocturne honeypot");
    let (code, v) = guest(&r, "POST", "/p/intake/inquiry", Some(&trap)).await;
    assert_eq!((code, v), (202, json!({ "ok": true })));
    assert_eq!(newest(&r).1, "spam", "trap -> spam, kept");
    assert_eq!(count(&r, ROWS), 3);

    r.booted.state.plugins.disable("intake").unwrap();
    for (m, url) in [
        ("GET", "/p/intake/form/inquiry"),
        ("GET", "/p/intake/slots"),
    ] {
        assert_eq!(guest(&r, m, url, None).await.0, 404, "{url}");
    }
    let (code, _) = guest(&r, "POST", "/p/intake/inquiry", Some(&json!({}))).await;
    assert_eq!(code, 404);
    assert_eq!(count(&r, ROWS), 3, "disable never deletes");
    r.booted.state.plugins.enable("intake").unwrap();
    assert_eq!(count(&r, ROWS), 3);
}

#[tokio::test]
async fn kernel_bucket_answers_429_after_the_burst() {
    let (r, _owner) = rig();
    for i in 0..PUBLIC_LIMIT.burst {
        let (code, _) = guest(&r, "GET", "/p/intake/form/inquiry", None).await;
        assert_eq!(code, 200, "request {i}");
    }
    let req = Request::get("/p/intake/form/inquiry").body(Body::empty());
    let (code, res, _) = r.send(req.unwrap()).await;
    assert_eq!(code, 429);
    assert!(res.headers().contains_key("retry-after"));
    let (code, _) = guest(&r, "POST", "/p/intake/inquiry", Some(&json!({}))).await;
    assert_eq!(code, 429, "the form shares the bucket");
}

async fn slots(r: &Rig) -> Value {
    let from = now_ms() + HOUR;
    let url = format!("/p/intake/slots?from={from}&to={}", from + 2 * 24 * HOUR);
    let (code, v) = guest(r, "GET", &url, None).await;
    assert_eq!(code, 200, "{v}");
    v
}

fn widths(v: &Value) -> Vec<i64> {
    let list = v["slots"].as_array().unwrap();
    let w = |s: &Value| s["end_ms"].as_i64().unwrap() - s["start_ms"].as_i64().unwrap();
    list.iter().map(w).collect()
}

#[tokio::test]
async fn slots_follow_settings_saved_at_runtime() {
    let (r, owner) = ready().await;
    let v = slots(&r).await;
    assert_eq!(
        (v["tz"].as_str(), v["slot_minutes"].as_i64()),
        (Some("UTC"), Some(60))
    );
    assert!(
        widths(&v).len() > 20 && widths(&v).iter().all(|w| *w == HOUR),
        "{v}"
    );

    save_rules(&r, &owner, &rules("00:00", "23:59", 120)).await;
    let v = slots(&r).await;
    assert_eq!(v["slot_minutes"], 120);
    assert!(
        !widths(&v).is_empty() && widths(&v).iter().all(|w| *w == 2 * HOUR),
        "{v}"
    );

    save_rules(&r, &owner, &rules("", "", 60)).await;
    assert_eq!(slots(&r).await["slots"], json!([]), "every day closed");
}

async fn quoted(r: &Rig, owner: &Who) -> String {
    assert_eq!(inquire(r, "Nocturne setup, two hours").await, 202);
    let url = format!("/p/intake/admin/inquiries/{}/quote", newest(r).0);
    let b = quote_body();
    let (code, _, text) = r.call("POST", &url, Some(owner), true, Some(&b)).await;
    assert_eq!(code, 200, "{text}");
    parse(&text)["token"].as_str().unwrap().to_owned()
}

#[tokio::test]
async fn two_racing_books_of_one_slot_give_200_and_409() {
    let (r, owner) = ready().await;
    let (a, b) = (quoted(&r, &owner).await, quoted(&r, &owner).await);
    let slot = slots(&r).await["slots"][0]["start_ms"].as_i64().unwrap();
    let mut bodies = Vec::new();
    for _ in 0..2 {
        let mut f = form(&r, "book").await;
        f["slot"] = json!(slot);
        bodies.push(f);
    }
    let (ua, ub) = (
        format!("/p/intake/quote/{a}/book"),
        format!("/p/intake/quote/{b}/book"),
    );
    let (x, y) = tokio::join!(
        guest(&r, "POST", &ua, Some(&bodies[0])),
        guest(&r, "POST", &ub, Some(&bodies[1]))
    );
    let mut codes = [x.0, y.0];
    codes.sort_unstable();
    assert_eq!(codes, [200, 409], "{x:?} {y:?}");
    let lost = if x.0 == 409 { x.1 } else { y.1 };
    assert_eq!(lost, json!({ "error": "intake.taken" }));
    assert_eq!(count(&r, "SELECT COUNT(*) FROM intake_bookings"), 1);
}
