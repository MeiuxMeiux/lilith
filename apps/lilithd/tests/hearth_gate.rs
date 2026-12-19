//! HEARTH-02: the pre-owner wizard gate. Off by default; once the tray enables it, only a
//! loopback, unproxied request with this boot's token reaches the wizard, and only while
//! no owner exists. Every miss is the same plain 404.

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;

use crate::rig::{reboot, rig, Rig};
use lilithd::wire::hearth::HEADER;

const PATH: &str = "/hearth/api/state";

async fn probe(r: &Rig, peer: Option<&str>, token: Option<&str>, extra: &[(&str, &str)]) -> u16 {
    let mut b = Request::builder().method("GET").uri(PATH);
    if let Some(t) = token {
        b = b.header(HEADER, t);
    }
    for (k, v) in extra {
        b = b.header(*k, *v);
    }
    let mut req = b.body(Body::empty()).unwrap();
    if let Some(p) = peer {
        let addr: SocketAddr = p.parse().unwrap();
        req.extensions_mut().insert(ConnectInfo(addr));
    }
    r.send(req).await.0
}

const LOCAL: Option<&str> = Some("127.0.0.1:50000");

fn enable(r: &Rig) -> String {
    let t = r.booted.wiring.hearth().enable("127.0.0.1:8787").unwrap();
    t.expect("first enable returns the token")
}

#[tokio::test]
async fn off_by_default_every_request_is_404() {
    let r = rig();
    assert_eq!(probe(&r, LOCAL, None, &[]).await, 404);
    assert_eq!(probe(&r, LOCAL, Some("00"), &[]).await, 404);
}

#[tokio::test]
async fn only_loopback_unproxied_with_this_token_gets_in() {
    let r = rig();
    let t = enable(&r);
    assert_eq!(t.len(), 64);
    assert!(
        r.booted
            .wiring
            .hearth()
            .enable("127.0.0.1:8787")
            .unwrap()
            .is_none(),
        "one token per boot"
    );
    let mut q = Request::get(PATH)
        .header(HEADER, &t)
        .body(Body::empty())
        .unwrap();
    q.extensions_mut()
        .insert(ConnectInfo("[::1]:4000".parse::<SocketAddr>().unwrap()));
    let (code, _, text) = r.send(q).await;
    assert_eq!(code, 200, "IPv6 loopback: {text}");
    assert!(text.contains(r#""wizard":"open""#), "{text}");
    assert_eq!(probe(&r, LOCAL, Some(&t), &[]).await, 200);
    // Made-to-fail twins: each one change from the 200 above.
    assert_eq!(probe(&r, LOCAL, None, &[]).await, 404, "no token");
    let flip = if t.ends_with('0') { "1" } else { "0" };
    let wrong = format!("{}{flip}", &t[..63]);
    assert_eq!(
        probe(&r, LOCAL, Some(&wrong), &[]).await,
        404,
        "wrong token"
    );
    assert_eq!(
        probe(&r, Some("192.168.1.9:5000"), Some(&t), &[]).await,
        404,
        "LAN peer"
    );
    assert_eq!(probe(&r, None, Some(&t), &[]).await, 404, "no peer info");
    for h in ["x-forwarded-for", "cf-connecting-ip", "forwarded"] {
        let code = probe(&r, LOCAL, Some(&t), &[(h, "203.0.113.7")]).await;
        assert_eq!(code, 404, "tunnel header {h}");
    }
}

#[tokio::test]
async fn an_owner_closes_the_wizard_on_the_same_boot() {
    let r = rig();
    let t = enable(&r);
    assert_eq!(probe(&r, LOCAL, Some(&t), &[]).await, 200);
    r.owner();
    assert_eq!(
        probe(&r, LOCAL, Some(&t), &[]).await,
        404,
        "live owner check"
    );
}

#[tokio::test]
async fn a_token_from_an_old_boot_fails() {
    let r = rig();
    let old = enable(&r);
    let r = reboot(r.dir);
    assert_eq!(
        probe(&r, LOCAL, Some(&old), &[]).await,
        404,
        "new boot, gate off"
    );
    let new = enable(&r);
    assert_ne!(old, new);
    assert_eq!(probe(&r, LOCAL, Some(&old), &[]).await, 404, "old token");
    assert_eq!(probe(&r, LOCAL, Some(&new), &[]).await, 200);
}
