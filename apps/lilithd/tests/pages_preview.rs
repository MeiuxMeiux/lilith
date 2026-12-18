//! W7-04a draft preview: the latest revision through the site renderer (skin + chrome),
//! no-store, frame-ancestors 'self'; it never publishes and never touches the site cache.
//! (The site shows a published page's latest revision, so drafts are draft-status pages.)
#![cfg(feature = "content")]

mod pages_kit;
use crate::rig;
use pages_kit as kit;

use kit::{on, page, para, public, save, status, URL};
use serde_json::json;

#[tokio::test]
async fn preview_has_its_own_headers_and_leaves_the_site_page_alone() {
    let (r, owner) = on();
    let id = page(&r, &owner, "about").await;
    save(&r, &owner, &id, 0, json!([para("Published words")])).await;
    status(&r, &owner, &id, "published").await;
    let (code, live) = public(&r, "/about").await;
    assert_eq!(code, 200);

    let url = format!("{URL}/{id}/preview");
    let (code, res, html) = r.call("GET", &url, Some(&owner), false, None).await;
    assert_eq!(code, 200, "{html}");
    let h = |k: &str| {
        res.headers()
            .get(k)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
    };
    assert!(
        h("content-type").starts_with("text/html"),
        "{}",
        h("content-type")
    );
    assert_eq!(h("cache-control"), "no-store");
    assert!(h("content-security-policy").contains("frame-ancestors 'self'"));
    assert!(
        html.contains("Published words") && html.contains("<title>"),
        "{html}"
    );

    let (code, again) = public(&r, "/about").await;
    assert_eq!(code, 200);
    assert_eq!(again, live, "public page unchanged");
}

#[tokio::test]
async fn preview_of_a_draft_never_makes_it_public() {
    let (r, owner) = on();
    let id = page(&r, &owner, "secret").await;
    save(&r, &owner, &id, 0, json!([para("Hidden")])).await;
    let url = format!("{URL}/{id}/preview");
    let (code, _, html) = r.call("GET", &url, Some(&owner), false, None).await;
    assert_eq!(code, 200);
    assert!(html.contains("Hidden"));
    assert_eq!(public(&r, "/secret").await.0, 404);
    let nope = format!("{URL}/nope/preview");
    let missing = r.call("GET", &nope, Some(&owner), false, None).await;
    assert_eq!(missing.0, 404);
}
