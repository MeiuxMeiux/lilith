//! DS-34 operator curtain verbs: on and off with no owner and no session, idempotent
//! (a repeat writes no switch row and no audit row), audited as `operator`, the plugin
//! enabled on first use, and a minted preview link opens the real site.
#![cfg(all(feature = "content", feature = "curtain"))]

use crate::rig;

use lilithd::wire::curtain::op;
use rig::rig;

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

fn count(r: &rig::Rig, q: &str) -> i64 {
    let n: (i64,) = r.booted.state.store.read(|c| c.one(q, ())).unwrap();
    n.0
}

async fn get(r: &rig::Rig, url: &str) -> (u16, axum::http::Response<axum::body::Body>, String) {
    let req = axum::http::Request::builder().uri(url);
    r.send(req.body(axum::body::Body::empty()).unwrap()).await
}

const AUDIT_ON: &str =
    "SELECT count(*) FROM audit_log WHERE action = 'curtain.on' AND actor = 'operator'";
const AUDIT_OFF: &str =
    "SELECT count(*) FROM audit_log WHERE action = 'curtain.off' AND actor = 'operator'";
const ROWS: &str = "SELECT count(*) FROM curtain_switch";

#[tokio::test]
async fn operator_raises_and_lowers_the_curtain_without_an_owner() {
    let r = rig();
    let b = &r.booted;
    assert!(op::run(b, &args(&["status"]))
        .unwrap()
        .starts_with("curtain off"));
    let on = op::run(b, &args(&["on"])).unwrap();
    assert!(on.starts_with("curtain on"), "{on}");
    assert!(
        b.state.plugins.is_enabled("curtain").unwrap(),
        "enabled on first use"
    );
    let again = op::run(b, &args(&["on"])).unwrap();
    assert!(again.contains("already on"), "{again}");
    assert_eq!(count(&r, ROWS), 1, "idempotent: one switch row");
    assert_eq!(count(&r, AUDIT_ON), 1, "audited once as operator");

    let (_, res, _) = get(&r, "/").await;
    let robots = res.headers()["x-robots-tag"].to_str().unwrap();
    assert!(robots.contains("noindex"), "curtain answers: {robots}");

    assert!(op::run(b, &args(&["off"]))
        .unwrap()
        .starts_with("curtain off"));
    assert!(op::run(b, &args(&["off"])).unwrap().contains("already off"));
    assert_eq!(count(&r, ROWS), 2);
    assert_eq!(count(&r, AUDIT_OFF), 1);
    assert!(op::run(b, &args(&["status"]))
        .unwrap()
        .starts_with("curtain off"));
}

#[tokio::test]
async fn operator_link_is_printed_once_and_bad_verbs_fail() {
    let r = rig();
    let b = &r.booted;
    op::run(b, &args(&["on"])).unwrap();
    let out = op::run(b, &args(&["link", "desk review", "3"])).unwrap();
    let path = out.lines().nth(1).unwrap().trim();
    assert!(path.starts_with("/p/curtain/enter/"), "{out}");
    let n = "SELECT count(*) FROM audit_log WHERE actor = 'operator'";
    assert!(count(&r, n) >= 2, "mint audited too");
    let (code, _, _) = get(&r, path).await;
    assert_eq!(code / 100, 3, "the door redirects home with a cookie");
    for bad in [
        &[][..],
        &["up"][..],
        &["on", "x"][..],
        &["link"][..],
        &["link", "a", "z"][..],
    ] {
        assert!(op::run(b, &args(bad)).is_err(), "{bad:?}");
    }
}
