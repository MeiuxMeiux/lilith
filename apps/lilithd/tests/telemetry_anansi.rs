//! BETA-PL-06 / E2E-02a: the Anansi rows for the telemetry plugin's public
//! `POST /p/telemetry/ingest` and `POST /p/telemetry/forget` (size cap + rate, no PoW),
//! run against the real plugin mounted in lilithd (`--features telemetry`): a normal
//! client reaches the handler, oversize is 413, one client's burst is 429.
#![cfg(feature = "telemetry")]

use crate::rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use axum::Router;
use tower::ServiceExt;

const INGEST: &str = "/p/telemetry/ingest";
const FORGET: &str = "/p/telemetry/forget";

async fn send(app: &Router, url: &str, peer: &str, body: String) -> (u16, bool) {
    let mut req = Request::post(url)
        .header("content-type", "application/json")
        .body(Body::from(body))
        .unwrap();
    let addr: SocketAddr = format!("{peer}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    let res = app.clone().oneshot(req).await.unwrap();
    (
        res.status().as_u16(),
        res.headers().contains_key("retry-after"),
    )
}

fn rig() -> rig::Rig {
    let r = rig::rig();
    r.booted.state.plugins.enable("telemetry").unwrap();
    r
}

#[tokio::test]
async fn ingest_and_forget_pass_normal_refuse_oversize_and_bursts() {
    let r = rig();
    let app = &r.app;
    let id = "a".repeat(32);
    let batch = format!("{{\"install_id\":\"{id}\",\"events\":[{{\"name\":\"app_open\"}}]}}");
    let forget = format!("{{\"install_id\":\"{id}\"}}");
    for (url, body, over, peer) in [
        (INGEST, batch, 33_000, "203.0.113.60"),
        (FORGET, forget, 2_000, "203.0.113.61"),
    ] {
        assert_eq!(
            send(app, url, peer, body.clone()).await,
            (200, false),
            "{url}"
        );
        let big = format!("{{\"pad\":\"{}\"}}", "n".repeat(over));
        assert_eq!(send(app, url, "203.0.113.62", big).await.0, 413, "{url}");
        let mut limited = None;
        for i in 0..30 {
            let (code, retry) = send(app, url, peer, body.clone()).await;
            if code == 429 {
                limited = Some((i, retry));
                break;
            }
            assert_eq!(code, 200, "{url} request {i}");
        }
        let (i, retry) = limited.unwrap_or_else(|| panic!("{url}: no 429"));
        assert!(retry && i > 0, "{url}: first refusal at {i}");
    }
}
