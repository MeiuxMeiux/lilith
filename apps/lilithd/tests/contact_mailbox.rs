//! DS-20 on the live app: a contact submission passes the real guard, stays an inquiry
//! (source site:contact) and becomes a thread in the catch-all (or the block's own
//! address) with the visitor as the counterpart, so a reply answers them. Nothing is
//! queued to send. Mail off: still accepted, the inquiry is kept. A no-JS post answers
//! 303 back to the page.
#![cfg(all(feature = "intake", feature = "mail"))]

mod intake_kit;
use crate::rig;

use axum::body::Body;
use axum::http::Request;
use intake_kit::{count, form, guest, rig};
use rig::Rig;
use serde_json::{json, Value};

const VISITOR: &str = "ada@visitor.example";

fn sql(r: &Rig, q: &str) {
    r.booted
        .state
        .store
        .write(|c| c.execute(q, []).map(|_| ()))
        .unwrap();
}

fn mail_on(r: &Rig) {
    r.booted.state.plugins.enable("mail").unwrap();
    sql(r, "INSERT INTO mail_settings (key, value, updated_ms) VALUES ('boxes.domain', 'nocturne.example', 0)");
    sql(
        r,
        "INSERT INTO mail_addresses (local_part, display_name, mode, is_catch_all, created_ms, updated_ms)
         VALUES ('bookings', 'Bookings', 'inbox', 0, 0, 0), ('info', 'Info', 'inbox', 1, 0, 0)",
    );
}

async fn submit(r: &Rig, extra: Value) -> u16 {
    let mut b = form(r, "contact").await;
    for (k, v) in [
        ("name", "Ada Nocturne"),
        ("email", VISITOR),
        ("subject", "Rooftop set"),
    ] {
        b[k] = json!(v);
    }
    b["message"] = json!("A Nocturne rooftop evening for forty guests.");
    for (k, v) in extra.as_object().unwrap() {
        b[k] = v.clone();
    }
    guest(r, "POST", "/p/intake/contact", Some(&b)).await.0
}

fn thread_in(r: &Rig, local: &str) -> i64 {
    let q = format!(
        "SELECT COUNT(*) FROM mail_threads t JOIN mail_addresses a ON a.id = t.address_id
         WHERE a.local_part = '{local}' AND t.counterpart = '{VISITOR}'"
    );
    count(r, &q)
}

const INQ: &str = "SELECT COUNT(*) FROM intake_inquiries WHERE source = 'site:contact'";

#[tokio::test]
async fn submission_threads_into_the_catch_all_and_nothing_is_sent() {
    let (r, _owner) = rig();
    mail_on(&r);
    assert_eq!(submit(&r, json!({})).await, 202);
    assert_eq!(count(&r, INQ), 1, "kept as an inquiry");
    assert_eq!(
        thread_in(&r, "info"),
        1,
        "catch-all thread, visitor is the counterpart"
    );
    let q = "SELECT COUNT(*) FROM mail_messages WHERE direction = 'in'";
    assert_eq!(count(&r, q), 1);
    assert_eq!(
        count(&r, "SELECT COUNT(*) FROM mail_outbox"),
        0,
        "nothing queued"
    );
}

#[tokio::test]
async fn the_blocks_mailbox_takes_the_thread() {
    let (r, _owner) = rig();
    mail_on(&r);
    assert_eq!(submit(&r, json!({ "box": "bookings" })).await, 202);
    assert_eq!(thread_in(&r, "bookings"), 1);
    assert_eq!(thread_in(&r, "info"), 0);
}

#[tokio::test]
async fn mail_off_still_accepts_and_keeps_the_inquiry() {
    let (r, _owner) = rig();
    assert_eq!(submit(&r, json!({})).await, 202);
    assert_eq!(count(&r, INQ), 1);
    let (code, v) = guest(&r, "POST", "/p/intake/contact", Some(&json!({}))).await;
    assert!(code == 202 || code == 400, "{code} {v}");
}

#[tokio::test]
async fn a_no_js_post_answers_303_back_to_the_page() {
    let (r, _owner) = rig();
    let body = format!("name=Ada&email={VISITOR}&message=Hello+Nocturne");
    let req = Request::builder()
        .method("POST")
        .uri("/p/intake/contact")
        .header("content-type", "application/x-www-form-urlencoded")
        .header("host", "nocturne.example")
        .header("referer", "http://nocturne.example/contact?x=1")
        .body(Body::from(body))
        .unwrap();
    let (code, res, _) = r.send(req).await;
    assert_eq!(code, 303);
    let to = res.headers()["location"].to_str().unwrap();
    assert_eq!(to, "/contact#contact-sent");
}
