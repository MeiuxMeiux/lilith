//! DS-76: lilithd links the changelog plugin behind feature `changelog`; a boot with it
//! compiled in registers it, enables it (what a product's `seed` does) and serves its public
//! pages at /p/changelog (page + whats-new.json). Before DS-76 `enable("changelog")` died
//! "not registered".
#![cfg(feature = "changelog")]

use crate::rig;

use axum::body::Body;
use axum::http::Request;

#[tokio::test]
async fn changelog_registers_enables_and_answers() {
    let r = rig::rig();
    let p = &r.booted.state.plugins;
    assert!(p.ids().iter().any(|id| id == "changelog"), "not registered");
    p.enable("changelog").expect("enable changelog");
    for (url, want) in [
        ("/p/changelog/ping", "changelog ok"),
        ("/p/changelog", "<"),
        ("/p/changelog/whats-new.json", "\"releases\":[]"),
    ] {
        let req = Request::get(url).body(Body::empty()).unwrap();
        let (code, _, text) = r.send(req).await;
        assert_eq!(code, 200, "{url}: {text}");
        assert!(text.contains(want), "{url}: {text}");
    }
}
