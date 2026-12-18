//! A private card (explicit or no Visibility line) never reaches any public output:
//! page, tag page, feed, API, search, or any public route.

use crate::common;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use lilith_plugin_roadmap::routes::router;
use tower::ServiceExt;

const SECRETS: [&str; 4] = ["Secret night mode", "Hidden lunar widget", "NOC-2", "NOC-3"];

fn clean(out: &str, path: &str) {
    for s in SECRETS {
        assert!(!out.contains(s), "{path} leaked {s:?}: {out}");
    }
}

#[test]
fn private_items_absent_from_every_api_output() {
    let (b, _) = common::board("roadmap-privacy-api");
    b.sync_cards(&common::nocturne()).unwrap();
    b.set_voting(true).unwrap();
    let page = b.page().unwrap();
    assert!(page.contains("Nocturne offline sync"));
    clean(&page, "page");
    clean(&b.tag_page("sync").unwrap(), "tag page");
    clean(&b.feed().unwrap().to_string(), "feed");
    clean(&b.api().unwrap().to_string(), "api");
    for q in ["secret", "hidden", "sync", "night", "lunar"] {
        clean(&format!("{:?}", b.search(q).unwrap()), "search");
    }
    assert_eq!(b.public_items().unwrap().len(), 1);
    assert_eq!(
        b.all_items().unwrap().len(),
        3,
        "private rows kept, just hidden"
    );
    let secret = b
        .all_items()
        .unwrap()
        .into_iter()
        .find(|i| !i.public)
        .unwrap();
    assert!(
        b.vote(&secret.id, "member-ada").is_err(),
        "no voting on private items"
    );
}

#[test]
fn requests_are_private_until_published() {
    let (b, _) = common::board("roadmap-privacy-req");
    let id = b
        .request("Secret night mode", "please", "member-ada")
        .unwrap();
    clean(&b.page().unwrap(), "page");
    clean(&b.api().unwrap().to_string(), "api");
    b.set_public(&id, true).unwrap();
    assert!(b.page().unwrap().contains("Secret night mode"));
}

#[test]
fn private_items_absent_from_every_route() {
    let (b, _) = common::board("roadmap-privacy-routes");
    b.sync_cards(&common::nocturne()).unwrap();
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();
    let paths = [
        "/",
        "/tags/sync",
        "/feed.json",
        "/api/items",
        "/search?q=secret",
        "/search?q=hidden",
        "/search?q=sync",
        "/search?q=NOC",
    ];
    for path in paths {
        let req = Request::get(path).body(Body::empty()).unwrap();
        let res = rt.block_on(router(b.clone()).oneshot(req)).unwrap();
        assert_eq!(res.status(), StatusCode::OK, "{path}");
        let body = rt
            .block_on(axum::body::to_bytes(res.into_body(), 1 << 20))
            .unwrap();
        clean(&String::from_utf8_lossy(&body), path);
    }
}
