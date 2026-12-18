//! W6-01b: the Archive nav links the Listen page. The link renders only on archive pages,
//! which already need `dantalion.view` (signed out 401, without the perm 403, so nobody
//! who cannot follow it sees it); its href is the host's Listen route, which answers 200
//! for the same caller.
#![cfg(feature = "dantalion")]

use crate::rig;

use axum::body::Body;
use axum::http::Request;
use lilithd::wire::listen::PAGE;
use rig::rig;

fn html(url: &str, cookie: Option<String>) -> Request<Body> {
    let req = Request::get(url).header("accept", "text/html");
    let req = match cookie {
        Some(c) => req.header("cookie", c),
        None => req,
    };
    req.body(Body::empty()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn archive_nav_links_listen_for_viewers_only() {
    let r = rig();
    let owner = r.owner();
    let editor = r.editor(&owner);
    r.booted.state.plugins.enable("dantalion").unwrap();

    let link = format!("<a href=\"{PAGE}\">Listen</a>");
    let (code, _, page) = r.send(html("/p/dantalion", Some(owner.cookie()))).await;
    assert_eq!(code, 200, "{page}");
    assert!(page.contains(&link), "Listen link missing: {page}");
    assert!(
        page.contains("<a href=\"/p/dantalion\">Archive</a>"),
        "{page}"
    );
    let (code, _, page) = r
        .send(html("/p/dantalion/search?q=x", Some(owner.cookie())))
        .await;
    assert_eq!(code, 200, "{page}");
    assert!(
        page.contains(&link),
        "every archive page carries the nav: {page}"
    );

    for (who, want) in [(None, 401), (Some(editor.cookie()), 403)] {
        let (code, _, page) = r.send(html("/p/dantalion", who)).await;
        assert_eq!(code, want, "{page}");
        assert!(
            !page.contains(&link),
            "no link without dantalion.view: {page}"
        );
    }

    let (code, _, page) = r.call("GET", PAGE, Some(&owner), false, None).await;
    assert_eq!(
        code, 200,
        "the link's target answers the same viewer: {page}"
    );
}
