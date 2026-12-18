//! SEC-T11 on the booted app: a public create is one `tickets.create` audit row, each
//! screenshot one `tickets.attach` row, written in the filing's transaction; rows hold
//! the number and reporter kind only (no title, body, page_url or file name); refused
//! posts write none; the chain verifies.
#![cfg(feature = "tickets")]

use crate::rig;
use crate::tickets_kit;

use lilith_kernel::audit::{verify, Verdict};
use serde_json::{json, Value};
use tickets_kit::{anon, post, report, rig, user, with, PNG};

/// `(actor, action, target, data)` for every `tickets.*` row, oldest first.
fn rows(r: &rig::Rig) -> Vec<(String, String, String, Value)> {
    let q = "SELECT actor, action, target, data FROM audit_log
             WHERE action LIKE 'tickets.%' ORDER BY seq";
    let raw: Vec<(String, String, String, String)> =
        r.booted.state.store.read(|c| c.all(q, [])).unwrap();
    let parse = |d: String| serde_json::from_str(&d).unwrap();
    raw.into_iter()
        .map(|(a, b, t, d)| (a, b, t, parse(d)))
        .collect()
}

fn intact(r: &rig::Rig) {
    let v = verify(&r.booted.state.store).unwrap();
    assert!(matches!(v, Verdict::Intact { .. }), "{v:?}");
}

/// No user text anywhere in the `tickets.*` rows.
fn no_text(r: &rig::Rig) {
    for (a, b, t, d) in rows(r) {
        let all = format!("{a}{b}{t}{d}");
        for word in ["Nocturne queue", "Reorder", "s.png", "/docs"] {
            assert!(!all.contains(word), "{word} leaked: {all}");
        }
    }
}

#[tokio::test]
async fn anonymous_create_is_one_row_with_number_and_anon() {
    let (r, _) = rig();
    let parts = with(report("bug"), "page_url", b"/docs?q=1");
    let (code, v) = anon(&r, parts).await;
    assert_eq!(code, 201, "{v}");
    let got = rows(&r);
    assert_eq!(got.len(), 1, "{got:?}");
    let (actor, action, target, data) = &got[0];
    assert_eq!(
        (actor.as_str(), action.as_str()),
        ("anon", "tickets.create")
    );
    assert_eq!(target.len(), 26, "target is the ticket id: {target}");
    assert_eq!(data, &json!({ "number": v["number"], "reporter": "anon" }));
    no_text(&r);
    intact(&r);
}

#[tokio::test]
async fn member_create_with_shots_adds_one_attach_row_each() {
    let (r, owner) = rig();
    let m = user(&r, &owner, "member");
    let parts = with(with(report("idea"), "shot", PNG), "shot", PNG);
    let (code, v) = post(&r, Some(&m), true, &parts).await;
    assert_eq!(code, 201, "{v}");
    let got = rows(&r);
    let actions: Vec<_> = got.iter().map(|g| g.1.as_str()).collect();
    assert_eq!(
        actions,
        ["tickets.create", "tickets.attach", "tickets.attach"]
    );
    let me = m.user.to_string();
    for (actor, _, target, data) in &got {
        assert_eq!((actor, target), (&me, &got[0].2));
        assert_eq!(
            (&data["number"], &data["reporter"]),
            (&v["number"], &json!(me))
        );
    }
    assert_eq!(got[1].3["attachment"].as_str().map(str::len), Some(26));
    assert_ne!(got[1].3["attachment"], got[2].3["attachment"]);
    no_text(&r);
    intact(&r);
}

#[tokio::test]
async fn refused_posts_write_no_row() {
    let (r, owner) = rig();
    let (code, _) = post(&r, None, false, &report("bug")).await;
    assert_eq!(code, 403, "no bot fields");
    let m = user(&r, &owner, "member");
    let (code, _) = post(&r, Some(&m), false, &report("bug")).await;
    assert_eq!(code, 403, "no csrf");
    let (code, _) = post(&r, Some(&m), true, &report("rant")).await;
    assert_eq!(code, 422, "bad kind");
    let bad = with(report("bug"), "shot", b"GIF89a not an image");
    let (code, _) = post(&r, Some(&m), true, &bad).await;
    assert_eq!(code, 422, "bad shot");
    assert!(rows(&r).is_empty(), "{:?}", rows(&r));
    intact(&r);
}
