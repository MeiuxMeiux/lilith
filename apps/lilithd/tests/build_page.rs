//! W8-06 / REL-03: `/build` reads the product's own book at boot (`[offer] book` in
//! lilith.toml): no book = not mounted (404). The fictional Nocturne book is unapproved, so
//! the page is dark except to a `settings.edit` holder; strict CSP, no native controls, no
//! "other stack" column. An approved but half-approved book shows only approved rows (P1).
#![cfg(feature = "intake")]

use crate::rig;

use lilithd::build_page::PAGE;
use rig::{rig, with_book, BOOK};

#[tokio::test(flavor = "multi_thread")]
async fn build_page_is_not_mounted_without_a_book() {
    let r = rig();
    let owner = r.owner();
    assert_eq!(r.call("GET", PAGE, Some(&owner), false, None).await.0, 404);
    assert_eq!(r.call("GET", "/build.css", None, false, None).await.0, 404);
}

#[tokio::test(flavor = "multi_thread")]
async fn build_page_is_dark_until_approved_and_has_no_native_controls() {
    let r = with_book(BOOK);
    let owner = r.owner();
    let editor = r.editor(&owner);
    assert_eq!(r.call("GET", PAGE, None, false, None).await.0, 404, "dark");
    assert_eq!(r.call("GET", PAGE, Some(&editor), false, None).await.0, 404);

    let (code, res, html) = r.call("GET", PAGE, Some(&owner), false, None).await;
    assert_eq!(code, 200, "{html}");
    let csp = res.headers()["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("default-src 'none'") || csp.contains("default-src 'self'"));
    assert!(!csp.contains("unsafe-inline") && !csp.contains("unsafe-eval"));
    for bad in [
        "<select",
        "checkbox",
        "type=\"radio\"",
        "<script>",
        "style=",
        "<style",
    ] {
        assert!(!html.contains(bad), "native/inline {bad:?}");
    }
    assert!(html.contains("noindex"), "unapproved book is not indexed");
    for ed in [
        "Nocturne Core",
        "Nocturne Site",
        "Nocturne Studio",
        "Nocturne Full",
    ] {
        assert!(html.contains(ed), "{ed} card");
    }
    assert!(
        !html.contains("Other stack"),
        "unapproved: other column hidden"
    );
    assert!(html.contains("$315"), "core total");

    let full = format!("{PAGE}?edition=full&m=credits&m=live-editor");
    let (code, _, html) = r.call("GET", &full, Some(&owner), false, None).await;
    assert_eq!(code, 200);
    assert!(
        html.contains("<li-switch name=\"m\" value=\"credits\""),
        "{html}"
    );
    assert!(html.contains("custom build"), "not-ready add-on");
    assert!(html.contains("$4,010"), "full total");

    let bad = format!("{PAGE}?edition=core&m=credits");
    assert_eq!(r.call("GET", &bad, Some(&owner), false, None).await.0, 400);
    let (code, res, _) = r.call("GET", "/build.css", None, false, None).await;
    assert_eq!(code, 200);
    let ct = res.headers()["content-type"].to_str().unwrap();
    assert!(ct.starts_with("text/css"));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_half_approved_book_shows_only_approved_rows() {
    // Book approved; only Core's base and sign-in's lilith row are approved.
    let book = BOOK
        .replacen("approved = false", "approved = true", 1)
        .replacen(
            "base = { hours = 4, cents = 20000, status = \"proposed\" }",
            "base = { hours = 4, cents = 20000, status = \"approved\" }",
            1,
        )
        .replacen(
            "lilith = { hours = 2, cents = 10000, status = \"proposed\" }",
            "lilith = { hours = 2, cents = 10000, status = \"approved\" }",
            1,
        );
    let r = with_book(&book);
    let (code, _, html) = r.call("GET", PAGE, None, false, None).await;
    assert_eq!(code, 200, "approved book is public");
    assert!(html.contains("Nocturne Core") && html.contains("Passkey sign-in"));
    for proposed in [
        "Nocturne Site",
        "Nocturne Full",
        "Audit log",
        "Desktop app",
        "$315",
    ] {
        assert!(
            !html.contains(proposed),
            "proposed row {proposed:?} published"
        );
    }
    assert!(html.contains("$270"), "core total from approved rows only");
    assert!(!html.contains("noindex"));
    let site = format!("{PAGE}?edition=site");
    assert_eq!(r.call("GET", &site, None, false, None).await.0, 400);
}
