//! SEC-M M2: refused tokens leave bounded `mcp.refused` summaries (one row per key and
//! minute, then one summary with the count), and each token has a call budget (429 +
//! `Retry-After`). In-process, manual clock, no sleeps.

mod common;

use std::sync::Arc;

use axum::http::{header, StatusCode};
use common::host::{host_rig, HostRig};
use common::http::{app_with, bearer, post, LIST};
use lilith_kernel::limits::ManualClock;
use lilith_kernel::mcp::REFUSED_ACTION;
use lilith_mcp::Scope;
use serde_json::Value;

/// `(target, data)` of every `mcp.refused` row, oldest first.
fn refused(h: &HostRig) -> Vec<(String, Value)> {
    h.audit_rows()
        .into_iter()
        .filter(|r| r.1 == REFUSED_ACTION)
        .map(|r| (r.2, serde_json::from_str(&r.3).unwrap()))
        .collect()
}

#[tokio::test]
async fn refused_storm_gives_bounded_rows_with_counts() {
    let h = host_rig();
    let clock = Arc::new(ManualClock::at(1));
    let app = app_with(&h, 10_000, 10_000, clock.clone());
    // well-formed, never minted: reaches the live lookup and is refused there
    let bogus = bearer(&format!("lat_{}_{}", "ab".repeat(6), "cd".repeat(32)));
    let auth = [(header::AUTHORIZATION, bogus.as_str())];
    for _ in 0..300 {
        assert_eq!(
            post(&app, &auth, LIST.into()).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
    for _ in 0..200 {
        assert_eq!(
            post(&app, &[], LIST.into()).await.0,
            StatusCode::UNAUTHORIZED
        );
    }
    let rows = refused(&h);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert_eq!(rows[0].0, "token:abababababab");
    assert_eq!(rows[0].1["reason"], "unauthorized");
    assert_eq!(rows[1].0, "token:none");
    assert_eq!(rows[1].1["reason"], "missing");
    for (_, d) in &rows {
        assert_eq!(d["count"], 1);
        assert_eq!(d["summary"], false);
        let ip = d["ip"].as_str().unwrap();
        assert_eq!(ip.len(), 32);
        assert!(!ip.contains("192.0.2.7"));
    }
    // the window closes: the next refusal flushes one summary per key with the totals
    clock.advance(61_000);
    post(&app, &[], LIST.into()).await;
    let rows = refused(&h);
    assert_eq!(rows.len(), 5, "{rows:?}");
    let sums: Vec<_> = rows[2..4]
        .iter()
        .filter(|r| r.1["summary"] == true)
        .collect();
    let count = |reason: &str| {
        sums.iter()
            .find(|r| r.1["reason"] == reason)
            .map(|r| r.1["count"].as_u64().unwrap())
    };
    assert_eq!(count("unauthorized"), Some(300));
    assert_eq!(count("missing"), Some(200));
    assert_eq!(rows[4].1["count"], 1);
    assert_eq!(rows[4].1["summary"], false);
    // no secret or request ever lands in a refusal row
    let all = format!("{:?}", h.audit_rows());
    assert!(!all.contains(&"cd".repeat(32)));
}

#[tokio::test]
async fn token_budget_is_429_with_retry_after() {
    let h = host_rig();
    let clock = Arc::new(ManualClock::at(1));
    let app = app_with(&h, 1_000, 3, clock.clone());
    let a = bearer(&h.rig.mint(&[Scope::ContentEdit]).token);
    let b = bearer(&h.rig.mint(&[Scope::ContentEdit]).token);
    let auth_a = [(header::AUTHORIZATION, a.as_str())];
    for _ in 0..3 {
        assert_eq!(post(&app, &auth_a, LIST.into()).await.0, StatusCode::OK);
    }
    let res = common::http::post_full(&app, &auth_a, LIST.into()).await;
    assert_eq!(res.0, StatusCode::TOO_MANY_REQUESTS);
    let retry: u64 = res.1.expect("Retry-After").parse().unwrap();
    assert!(retry >= 1);
    // another token keeps its own budget
    let auth_b = [(header::AUTHORIZATION, b.as_str())];
    assert_eq!(post(&app, &auth_b, LIST.into()).await.0, StatusCode::OK);
    let rows = refused(&h);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].1["reason"], "budget");
    // the bucket refills with time
    clock.advance(retry * 1000);
    assert_eq!(post(&app, &auth_a, LIST.into()).await.0, StatusCode::OK);
}
