//! The layer through `http::with_layers`, in-process (tower oneshot), no sleeps.

use super::*;
use crate::http::{with_layers, HttpOptions, DEFAULT_BODY_LIMIT};
use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{Request, StatusCode},
    response::Response,
    routing::get,
    Router,
};
use std::{net::SocketAddr, sync::Arc};
use tower::ServiceExt;

fn app(clock: &ManualClock) -> Router {
    app_with(clock, &[])
}

fn app_with(clock: &ManualClock, trusted: &[&str]) -> Router {
    let opts = HttpOptions {
        slug: "nocturne".into(),
        body_limit: DEFAULT_BODY_LIMIT,
        upload_limit: DEFAULT_BODY_LIMIT,
        assets_dir: None,
    };
    let limit = Limit {
        burst: 2,
        per_sec: 0.5,
    };
    let list: Vec<String> = trusted.iter().map(|s| s.to_string()).collect();
    let proxies = Proxies::parse(&list).unwrap();
    let rl = RateLimit::with_proxies(
        Salt::generate(),
        Arc::new(clock.clone()),
        limit,
        64,
        proxies,
    );
    let routes = Router::new().route("/signup", get(|| async { "ok" }));
    with_layers(rl.apply(routes), &opts)
}

async fn hit(app: &Router, ip: &str, account: Option<&str>) -> Response {
    hit_xff(app, ip, account, &[]).await
}

async fn hit_xff(app: &Router, ip: &str, account: Option<&str>, xff: &[&str]) -> Response {
    let mut b = Request::builder().uri("/signup");
    for line in xff {
        b = b.header("x-forwarded-for", *line);
    }
    let mut req = b.body(Body::empty()).unwrap();
    let addr: SocketAddr = format!("{ip}:4000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    if let Some(a) = account {
        req.extensions_mut().insert(AccountId(a.into()));
    }
    app.clone().oneshot(req).await.unwrap()
}

#[tokio::test]
async fn burst_over_limit_gets_429_with_retry_after() {
    let clock = ManualClock::at(0);
    let app = app(&clock);
    assert_eq!(codes(&app, "198.51.100.1", &[&[], &[]]).await, [200, 200]);
    let res = hit(&app, "198.51.100.1", None).await;
    assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(res.headers()["retry-after"], "2");
    assert!(res.headers().contains_key("content-security-policy"));
    assert!(res.headers().contains_key("x-request-id"));
    assert_eq!(
        hit(&app, "198.51.100.2", None).await.status(),
        StatusCode::OK
    );
    clock.advance(2_000);
    assert_eq!(
        hit(&app, "198.51.100.1", None).await.status(),
        StatusCode::OK
    );
}

#[tokio::test]
async fn account_bucket_spans_ips() {
    let clock = ManualClock::at(0);
    let app = app(&clock);
    for ip in ["192.0.2.1", "192.0.2.2"] {
        assert_eq!(hit(&app, ip, Some("acct-1")).await.status(), StatusCode::OK);
    }
    let res = hit(&app, "192.0.2.3", Some("acct-1")).await;
    assert_eq!(res.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(
        hit(&app, "192.0.2.3", Some("acct-2")).await.status(),
        StatusCode::OK
    );
}

async fn codes(app: &Router, peer: &str, xffs: &[&[&str]]) -> Vec<u16> {
    let mut out = Vec::new();
    for x in xffs {
        out.push(hit_xff(app, peer, None, x).await.status().as_u16());
    }
    out
}

#[tokio::test]
async fn forged_xff_from_untrusted_peer_is_ignored() {
    let clock = ManualClock::at(0);
    let app = app_with(&clock, &["10.0.0.0/8"]);
    let xffs: &[&[&str]] = &[&["203.0.113.1"], &["203.0.113.2"], &["203.0.113.3"]];
    assert_eq!(codes(&app, "198.51.100.9", xffs).await, [200, 200, 429]);
}

#[tokio::test]
async fn trusted_peer_gives_rightmost_untrusted_hop() {
    let clock = ManualClock::at(0);
    let app = app_with(&clock, &["10.0.0.0/8"]);
    let c = "203.0.113.5";
    let xffs: &[&[&str]] = &[&[c], &["6.6.6.6, 203.0.113.5, 10.1.2.3"], &["7.7.7.7", c]];
    assert_eq!(codes(&app, "10.0.0.1", xffs).await, [200, 200, 429]);
    assert_eq!(codes(&app, "10.0.0.2", &[&["203.0.113.6"]]).await, [200]);
}

#[tokio::test]
async fn default_empty_list_keeps_peer_only() {
    let clock = ManualClock::at(0);
    let app = app(&clock);
    let xffs: &[&[&str]] = &[&["203.0.113.1"], &["203.0.113.2"], &["203.0.113.3"]];
    assert_eq!(codes(&app, "10.0.0.1", xffs).await, [200, 200, 429]);
}

#[test]
fn config_trusted_proxies_default_empty_and_parses() {
    let base = std::path::Path::new("/nonexistent");
    let none = crate::config::from_str("name = \"Nocturne\"", base).unwrap();
    assert!(none.config.trusted_proxies.is_empty());
    let set = "name = \"Nocturne\"\ntrusted_proxies = [\"10.0.0.0/8\", \"::1\"]";
    let l = crate::config::from_str(set, base).unwrap();
    assert!(l.warnings.is_empty(), "{:?}", l.warnings);
    let p = Proxies::parse(&l.config.trusted_proxies).unwrap();
    assert!(p.trusts("10.9.9.9".parse().unwrap()) && !p.trusts("11.0.0.1".parse().unwrap()));
    assert_eq!(
        Proxies::parse(&["10.0.0.0/33".into()]).unwrap_err().0,
        "10.0.0.0/33"
    );
}
