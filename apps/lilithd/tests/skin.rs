//! W3-07b: the admin default skin + mode is stamped on `<html>` on the first request; a
//! visitor cookie overrides it unless user_choice is off; a signed-out choice sets the
//! cookie same-origin only.
#![cfg(feature = "content")]

use crate::rig;
mod skin_page;

use axum::body::Body;
use axum::http::Request;
use rig::rig;
use skin_page::{get, head, settings, site_on};

#[tokio::test]
async fn default_is_stamped_on_the_first_request() {
    let r = rig();
    site_on(&r).await;
    let (code, html, _) = get(&r, "/", "").await;
    assert_eq!(
        code, 404,
        "no home page yet: the skin 404 still wears the look"
    );
    let (tag, href) = head(&html);
    assert!(
        tag.contains("data-skin=\"vesper\" data-theme=\"auto\""),
        "{tag}"
    );
    assert!(href.starts_with("/assets/skin."), "{href}");
    let (code, css, _) = get(&r, &href, "").await;
    assert_eq!(code, 200);
    assert!(css.contains("[data-theme=\"auto\"]") && css.contains("--li-bg:"));
}

#[tokio::test]
async fn cookie_choice_wears_its_pack_unless_switched_off() {
    let r = rig();
    let owner = site_on(&r).await;
    let (_, html, _) = get(&r, "/", "li_skin=paper.light").await;
    let (tag, href) = head(&html);
    assert!(
        tag.contains("data-skin=\"paper\" data-theme=\"light\""),
        "{tag}"
    );
    assert!(href.starts_with("/assets/skin-paper."), "{href}");
    assert_eq!(get(&r, &href, "").await.0, 200);
    let (_, html, _) = get(&r, "/", "li_skin=nope.light").await;
    assert!(head(&html)
        .0
        .contains("data-skin=\"vesper\" data-theme=\"auto\""));

    let off = r#"{"default":{"pack":"velvet"},"mode_default":"dark","user_choice":"off"}"#;
    assert_eq!(settings(&r, &owner, off).await, 200);
    let (_, html, _) = get(&r, "/", "li_skin=paper.light").await;
    let tag = head(&html).0;
    assert!(
        tag.contains("data-skin=\"velvet\" data-theme=\"dark\""),
        "{tag}"
    );
    let put = Request::builder()
        .method("PUT")
        .uri("/skin/choice")
        .header("content-type", "application/json")
        .header("sec-fetch-site", "same-origin")
        .body(Body::from(r#"{"skin":"paper","mode":"light"}"#))
        .unwrap();
    assert_eq!(r.send(put).await.0, 403, "user_choice off refuses a choice");
}

#[tokio::test]
async fn signed_out_choice_sets_the_cookie_same_origin_only() {
    let r = rig();
    site_on(&r).await;
    let put = |site: Option<&str>| {
        let mut b = Request::builder()
            .method("PUT")
            .uri("/skin/choice")
            .header("content-type", "application/json");
        if let Some(s) = site {
            b = b.header("sec-fetch-site", s);
        }
        b.body(Body::from(r#"{"skin":"nocturne","mode":null}"#))
            .unwrap()
    };
    assert_eq!(r.send(put(None)).await.0, 403);
    assert_eq!(r.send(put(Some("cross-site"))).await.0, 403);
    let (code, res, _) = r.send(put(Some("same-origin"))).await;
    assert_eq!(code, 200);
    let set = res.headers().get("set-cookie").unwrap().to_str().unwrap();
    assert!(
        set.starts_with("li_skin=nocturne.-;") && set.contains("HttpOnly"),
        "{set}"
    );
}
