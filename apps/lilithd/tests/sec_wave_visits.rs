//! OH-10 (visits): adversarial checks on the first-party counter. No `visits_*` column
//! can hold a visitor's identity; every read refuses an editor; forget and retention
//! refuse an editor even stepped up and an owner's CSRF-less post; retention clamps a
//! hostile value; one client hammering pages stays one unique (its views are capped per
//! page: sec_wave_visits_cap.rs).
#![cfg(all(feature = "visits", feature = "content"))]

use crate::rig;

use std::time::Duration;

use axum::body::Body;
use axum::http::Request;
use rig::{parse, Rig, Who};
use serde_json::Value;

const IDENTITY: &[&str] = &[
    "ip",
    "addr",
    "agent",
    "ua",
    "cookie",
    "visitor",
    "session",
    "user",
    "email",
    "referrer",
    "url",
    "hash",
    "fingerprint",
];

fn one(r: &Rig, sql: &str) -> String {
    let (s,): (Option<String>,) = r.booted.state.store.read(|c| c.one(sql, [])).unwrap();
    s.unwrap_or_default()
}

#[tokio::test]
async fn visits_tables_have_no_identity_column() {
    let r = rig::rig();
    r.booted.state.plugins.enable("visits").unwrap();
    let tables = one(
        &r,
        "SELECT group_concat(name) FROM sqlite_master WHERE type = 'table' AND name LIKE 'visits%'",
    );
    assert!(tables.contains("visits_daily"), "{tables}");
    for t in tables.split(',') {
        let cols = one(
            &r,
            &format!("SELECT group_concat(name) FROM pragma_table_info('{t}')"),
        );
        for c in cols.split(',') {
            let bad = IDENTITY
                .iter()
                .any(|w| c == *w || c.split('_').any(|p| p == *w));
            assert!(!bad, "{t}.{c} could hold a visitor identity");
        }
    }
}

#[tokio::test]
async fn reads_and_writes_refuse_editors_and_csrf_less_posts() {
    let r = rig::rig();
    r.booted.state.plugins.enable("visits").unwrap();
    let owner = r.step_up(&r.owner());
    let editor = r.step_up(&r.editor(&owner));
    for p in ["summary", "pages", "referrers", "devices"] {
        let url = format!("/p/visits/api/{p}");
        assert_eq!(
            r.call("GET", &url, Some(&editor), false, None).await.0,
            403,
            "{p}"
        );
    }
    for p in ["forget?before=2026-01-01", "retention?days=30"] {
        let url = format!("/p/visits/api/{p}");
        assert_eq!(
            r.call("POST", &url, Some(&editor), true, None).await.0,
            403,
            "{p}"
        );
        let (code, _, _) = r.call("POST", &url, Some(&owner), false, None).await;
        assert!((400..500).contains(&code), "{p}: CSRF-less post got {code}");
    }
    let url = "/p/visits/api/retention?days=-9999";
    let (code, _, text) = r.call("POST", url, Some(&owner), true, None).await;
    assert_eq!(code, 200, "{text}");
    let kept = parse(&text)["retention_days"].as_i64().unwrap();
    assert!(kept >= 30, "a hostile retention is clamped, got {kept}");
    let audit = one(
        &r,
        "SELECT CAST(COUNT(*) AS TEXT) FROM audit_log WHERE action LIKE 'visits.%'",
    );
    assert_ne!(audit, "0", "owner writes are audited");
}

async fn hit(r: &Rig, path: &str) {
    let req = Request::get(path)
        .header("accept", "text/html")
        .header("accept-language", "en-US,en;q=0.9")
        .header(
            "user-agent",
            "Mozilla/5.0 (X11; Linux x86_64) Firefox/140.0",
        )
        .body(Body::empty())
        .unwrap();
    r.send(req).await;
}

async fn summary(r: &Rig, who: &Who, want: i64) -> Value {
    for _ in 0..150 {
        let (_, _, t) = r
            .call("GET", "/p/visits/api/summary", Some(who), false, None)
            .await;
        let s = parse(&t);
        if s["total"].as_i64() == Some(want) {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("total never reached {want}");
}

#[tokio::test]
async fn one_client_hammering_stays_one_unique() {
    let r = rig::rig();
    r.booted.state.plugins.enable("content").unwrap();
    r.booted.state.plugins.enable("visits").unwrap();
    let owner = r.owner();
    for i in 0..40 {
        hit(&r, &format!("/no-such-page-{i}")).await;
    }
    let s = summary(&r, &owner, 40).await;
    assert_eq!(s["uniques"].as_i64(), Some(1), "{s}");
    let (_, _, t) = r
        .call("GET", "/p/visits/api/pages", Some(&owner), false, None)
        .await;
    let rows = parse(&t)["rows"].as_array().cloned().unwrap_or_default();
    assert!(
        rows.len() <= 1,
        "404 paths fold into one row, never 40: {rows:?}"
    );
}
