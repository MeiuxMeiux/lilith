//! W3-07d no flash: the first HTML response already carries the resolved skin + mode on
//! `<html>` and the hashed sheet href (signed out, signed in with a stored choice, mode
//! auto), and no client script could decide the look afterwards.
#![cfg(feature = "content")]

use crate::rig;
mod skin_page;

use rig::rig;
use skin_page::{get, head, settings, site_on};

/// `<prefix><16 hex>.css`: a content-hashed sheet URL.
fn hashed(href: &str, prefix: &str) -> bool {
    href.strip_prefix(prefix)
        .and_then(|h| h.strip_suffix(".css"))
        .is_some_and(|h| h.len() == 16 && h.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// Every `<script` is inert JSON-LD data or the islands module; nothing reads the theme on the client.
fn no_deciding_script(html: &str) {
    for (i, _) in html.match_indices("<script") {
        let tag = &html[i..i + html[i..].find('>').unwrap()];
        // DS-80: the external islands module (motion markers) loads on every page; it never picks a theme.
        let islands = tag.contains("type=\"module\" src=\"/assets/islands.");
        assert!(
            islands || tag.contains("type=\"application/ld+json\""),
            "{tag}"
        );
    }
    for word in [
        "matchMedia",
        "localStorage",
        "dataset.theme",
        "setAttribute",
    ] {
        assert!(!html.contains(word), "client theming hint {word}");
    }
}

#[tokio::test]
async fn signed_out_default_auto_is_in_the_first_byte() {
    let r = rig();
    site_on(&r).await;
    let (_, html, _) = get(&r, "/", "").await;
    let (tag, href) = head(&html);
    assert!(
        tag.contains("data-skin=\"vesper\" data-theme=\"auto\""),
        "{tag}"
    );
    assert!(hashed(&href, "/assets/skin."), "{href}");
    no_deciding_script(&html);
    let (code, css, _) = get(&r, &href, "").await;
    assert_eq!(code, 200);
    assert!(
        css.contains("@media (prefers-color-scheme: light)"),
        "auto is CSS-only"
    );
}

#[tokio::test]
async fn signed_in_choice_is_in_the_first_byte() {
    let r = rig();
    let owner = site_on(&r).await;
    let body = Some(r#"{"skin":"paper","mode":"light"}"#);
    let put = r.call("PUT", "/skin/choice", Some(&owner), true, body);
    assert_eq!(put.await.0, 200);
    let (_, html, _) = get(&r, "/", &owner.cookie()).await;
    let (tag, href) = head(&html);
    assert!(
        tag.contains("data-skin=\"paper\" data-theme=\"light\""),
        "{tag}"
    );
    assert!(hashed(&href, "/assets/skin-paper."), "{href}");
    no_deciding_script(&html);
    assert_eq!(get(&r, &href, "").await.0, 200);

    // An explicit "auto" mode is stamped as auto (CSS media query picks the variant).
    let auto = Some(r#"{"skin":"velvet","mode":"auto"}"#);
    let put = r.call("PUT", "/skin/choice", Some(&owner), true, auto);
    assert_eq!(put.await.0, 200);
    let (_, html, _) = get(&r, "/", &owner.cookie()).await;
    let (tag, href) = head(&html);
    assert!(
        tag.contains("data-skin=\"velvet\" data-theme=\"auto\""),
        "{tag}"
    );
    assert!(hashed(&href, "/assets/skin-velvet."), "{href}");
}

#[tokio::test]
async fn diy_default_points_at_the_derived_sheet() {
    let r = rig();
    let owner = site_on(&r).await;
    let diy =
        r##"{"default":{"seeds":["#7c5cff","#1b1830"]},"mode_default":"dark","user_choice":"on"}"##;
    assert_eq!(settings(&r, &owner, diy).await, 200);
    let (_, html, _) = get(&r, "/", "").await;
    let (tag, href) = head(&html);
    assert!(
        tag.contains("data-skin=\"diy\" data-theme=\"dark\""),
        "{tag}"
    );
    assert!(hashed(&href, "/skin/diy."), "{href}");
    no_deciding_script(&html);
}
