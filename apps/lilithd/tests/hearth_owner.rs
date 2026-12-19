//! HEARTH-03a: wizard step 3. Behind the HEARTH-02 gate, `POST /hearth/api/owner` hands the
//! Hearth page this boot's one-time setup token, which then begins the normal setup
//! ceremony. Off, wrong token, or an owner already present: the gate's plain 404.

use std::net::SocketAddr;

use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::Request;

use crate::rig::{parse, rig, Rig};
use lilithd::wire::hearth::HEADER;

async fn owner(r: &Rig, token: Option<&str>) -> (u16, String) {
    let mut b = Request::builder().method("POST").uri("/hearth/api/owner");
    if let Some(t) = token {
        b = b.header(HEADER, t);
    }
    let mut req = b.body(Body::empty()).unwrap();
    let peer: SocketAddr = "127.0.0.1:50000".parse().unwrap();
    req.extensions_mut().insert(ConnectInfo(peer));
    let (code, _, text) = r.send(req).await;
    (code, text)
}

#[tokio::test]
async fn the_gate_hands_over_the_boot_setup_token_and_it_begins_a_ceremony() {
    let r = rig();
    assert_eq!(owner(&r, None).await.0, 404, "gate off");
    let t = r.booted.wiring.hearth().enable("127.0.0.1:8787").unwrap();
    let t = t.unwrap();
    assert_eq!(owner(&r, None).await.0, 404, "no wizard token");
    let (code, text) = owner(&r, Some(&t)).await;
    assert_eq!(code, 200, "{text}");
    let setup = parse(&text)["token"].as_str().unwrap().to_string();
    let link = r.booted.setup_link.clone().unwrap();
    assert!(
        link.ends_with(&format!("#{setup}")),
        "the boot link's own token"
    );
    let body = format!(r#"{{"token":"{setup}","name":"Nocturne Owner"}}"#);
    let (code, _, text) = r
        .call("POST", "/admin/api/setup/begin", None, false, Some(&body))
        .await;
    assert_eq!(code, 200, "{text}");
    assert!(parse(&text)["challenge"].is_string(), "{text}");
}

#[tokio::test]
async fn an_owner_closes_the_handover() {
    let r = rig();
    let t = r.booted.wiring.hearth().enable("127.0.0.1:8787").unwrap();
    let t = t.unwrap();
    assert_eq!(owner(&r, Some(&t)).await.0, 200);
    r.owner();
    assert_eq!(owner(&r, Some(&t)).await.0, 404, "owner exists");
}
