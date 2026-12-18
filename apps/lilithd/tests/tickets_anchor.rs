//! DS-49 feedback kit: a pinned report's spot reaches the staff detail (`anchor`, the newest
//! pin), also on the fullest form; an unpinned one reads `anchor: null`.
#![cfg(feature = "tickets")]

use crate::rig;
use crate::tickets_kit;

use serde_json::{json, Value};
use tickets_kit::{anon, id_of, report, rig, with, PNG};

async fn detail(r: &rig::Rig, who: &rig::Who, id: &str) -> Value {
    let url = format!("/admin/api/tickets/{id}");
    let (code, _, text) = r.call("GET", &url, Some(who), false, None).await;
    assert_eq!(code, 200, "{text}");
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
async fn staff_detail_carries_the_pin() {
    let (r, owner) = rig();
    // The fullest form: page_url, three shots and the five pin fields (MAX_PARTS).
    let mut parts = with(report("bug"), "page_url", b"/radio");
    for _ in 0..3 {
        parts = with(parts, "shot", PNG);
    }
    for (k, v) in [
        ("x_pct", "12.5"),
        ("y_pct", "40"),
        ("selector", "main > h2"),
        ("viewport", "390x844"),
        ("skin", "obsidian"),
    ] {
        parts = with(parts, k, v.as_bytes());
    }
    let (code, v) = anon(&r, parts).await;
    assert_eq!(code, 201, "{v}");
    let id = id_of(&r, &owner, &v["number"]).await;
    let got = detail(&r, &owner, &id).await;
    let want = json!({"x_pct": 12.5, "y_pct": 40.0, "selector": "main > h2", "viewport": "390x844", "skin": "obsidian"});
    assert_eq!(got["anchor"], want);

    let (code, v) = anon(&r, report("idea")).await;
    assert_eq!(code, 201, "{v}");
    let id = id_of(&r, &owner, &v["number"]).await;
    assert!(detail(&r, &owner, &id).await["anchor"].is_null());
}
