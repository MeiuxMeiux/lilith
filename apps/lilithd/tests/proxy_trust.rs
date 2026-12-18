//! BETA-SEC-PROXY-2: lilithd limiters key on config `trusted_proxies`. `POST /mcp` sits
//! outside the Anansi mount, so its kernel limiter alone shows the config is honoured.
//! One test in its own binary: the boot-set proxy list is process state, never shared.

mod rig;

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;
use lilithd::wire::anansi::set_proxies;

/// `POST /mcp` from TCP `peer`; `xff` lines are sent as separate header lines.
fn mcp(peer: &str, xff: &[&str]) -> Request<Body> {
    let mut b = Request::builder()
        .method("POST")
        .uri("/mcp")
        .header("content-type", "application/json");
    for line in xff {
        b = b.header("x-forwarded-for", *line);
    }
    let mut req = b.body(Body::from("{}")).unwrap();
    let addr: SocketAddr = format!("{peer}:40000").parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(addr));
    req
}

#[tokio::test]
async fn config_trusted_proxy_is_honoured_and_a_second_line_cannot_spoof() {
    let dir = tempfile::tempdir().unwrap();
    let toml = format!("{}trusted_proxies = [\"127.0.0.1\"]\n", rig::TOML);
    std::fs::write(dir.path().join("lilith.toml"), toml).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    let r = rig::reboot(dir);
    // Set once: the same list again is a no-op, another list never overwrites.
    assert!(set_proxies(&["127.0.0.1".into()]).is_ok());
    assert!(set_proxies(&["10.0.0.0/8".into()]).is_err());
    assert!(set_proxies(&["nonsense".into()]).is_err());

    // The guest forges line one each time; the trusted proxy appends the real peer.
    for i in 0..60 {
        let forged = format!("198.51.100.{i}");
        let (code, _, _) = r.send(mcp("127.0.0.1", &[&forged, "203.0.113.9"])).await;
        assert_ne!(code, 429, "hit {i}");
    }
    let (code, _, _) = r
        .send(mcp("127.0.0.1", &["198.51.100.99", "203.0.113.9"]))
        .await;
    assert_eq!(code, 429, "same real client behind the proxy");
    // Another client through the same proxy has its own bucket (config honoured).
    let (code, _, _) = r.send(mcp("127.0.0.1", &["192.0.2.1"])).await;
    assert_ne!(code, 429, "distinct client via trusted proxy");

    // An untrusted peer's XFF is ignored: rotating it never buys a fresh bucket.
    for i in 0..60 {
        let forged = format!("192.0.2.{}", 100 + i);
        let (code, _, _) = r.send(mcp("203.0.113.50", &[&forged])).await;
        assert_ne!(code, 429, "untrusted hit {i}");
    }
    let (code, _, _) = r.send(mcp("203.0.113.50", &["192.0.2.250"])).await;
    assert_eq!(code, 429, "untrusted peer keyed on itself");
}
