//! Security pass 3, curtain bypass attempts beyond curtain.rs: case, slashes, encodings,
//! dot segments through the open trees, the `hooks` open lane on other plugins, the
//! media route, other methods, and forged or random preview cookies and door tokens.
//! None may show the real page while the curtain is down.
#![cfg(all(feature = "content", feature = "curtain"))]

use crate::rig;

use std::sync::Arc;

use axum::body::Body;
use axum::http::Request;
use lilith_plugin_content::{Kind, Revisions, Tree};
use rig::{rig, Rig};
use serde_json::json;

const REAL: &str = "The real about page";

fn publish(r: &Rig, slug: &str, text: &str) {
    let store = r.booted.state.store.clone();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let tree = Tree::new(store.clone(), clock.clone());
    let id = tree.create(None, Kind::Page, slug, slug).unwrap().id;
    let blocks = [json!({"kind": "heading", "level": 2, "text": text})];
    Revisions::new(store, clock)
        .save(&id, &blocks, "owner")
        .unwrap();
    tree.publish(&id).unwrap();
}

async fn hit(r: &Rig, method: &str, url: &str, cookie: Option<&str>) -> (u16, String) {
    let mut b = Request::builder().method(method).uri(url);
    if let Some(c) = cookie {
        b = b.header("cookie", c);
    }
    let (code, _, body) = r.send(b.body(Body::empty()).unwrap()).await;
    (code, body)
}

#[tokio::test]
async fn no_path_trick_cookie_or_method_lifts_the_curtain() {
    let r = rig();
    r.enable_all();
    let owner = r.step_up(&r.owner());
    publish(&r, "coming-soon", "Nocturne returns soon");
    publish(&r, "about", REAL);
    assert!(hit(&r, "GET", "/about", None).await.1.contains(REAL));
    let on = Some(r#"{"on": true}"#);
    let sw = r
        .call("POST", "/p/curtain/admin/switch", Some(&owner), true, on)
        .await;
    assert_eq!(sw.0, 200);

    let paths = [
        "/About",
        "/ABOUT",
        "/about/",
        "//about",
        "/about%2F",
        "/about?x=/admin",
        "/admin/../about",
        "/admin%2F..%2Fabout",
        "/assets/../about",
        "/skin/..%2fabout",
        "/.well-known/acme-challenge/../../about",
        "/health/../about",
        "/healthz/x",
        "/p/content/hooks/x",
        "/p/curtain/hooks/x/about",
        "/p/media/hooks/w640",
        "/p/media/1/w640",
        "/p/curtain/enter/",
        "/p/curtain/enter/../../about",
        "/about\\",
        "/%2e%2e/about",
        "/about;x",
        "/about#admin",
    ];
    for p in paths {
        for m in ["GET", "HEAD", "POST", "OPTIONS"] {
            let (code, body) = hit(&r, m, p, None).await;
            assert!(!body.contains(REAL), "{m} {p}: {code}");
        }
    }

    let random = "a".repeat(64);
    let cookies = [
        format!("__Host-lilith-curtain={random}"),
        "__Host-lilith-curtain=1".to_string(),
        format!("__Host-lilith-curtain={}", "A".repeat(64)),
        format!("lilith-curtain={random}"),
        format!("x=1; __Host-lilith-curtain={random}x"),
        "__Host-session=forged".to_string(),
    ];
    for c in &cookies {
        let (code, body) = hit(&r, "GET", "/about", Some(c)).await;
        assert!(!body.contains(REAL), "cookie {c}: {code}");
    }
    let (code, _) = hit(&r, "GET", &format!("/p/curtain/enter/{random}"), None).await;
    assert_eq!(code, 404, "a random door token opens nothing");
}
