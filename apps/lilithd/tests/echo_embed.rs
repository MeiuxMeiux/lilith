//! W4-07c: the real app's headers. Only `/p/echo/embed/<hash>` may be framed: its CSP
//! says `frame-ancestors 'self'` and it sends no X-Frame-Options; the OG PNG and
//! `/health` keep `frame-ancestors 'none'` and `X-Frame-Options: DENY`.

use crate::rig;

use lilith_skin::render::{OgImage, Page};
use rig::rig;

#[tokio::test]
async fn only_the_embed_route_is_framable() {
    let r = rig();
    r.booted.state.plugins.enable("echo").unwrap();
    let page = Page {
        path: "/notes/moonrise".into(),
        title: "Moonrise".into(),
        ..Page::default()
    };
    let og = lilithd::wire::echo::og("Nocturne", &r.booted.state.store);
    let png = og.og_image(&page).unwrap();
    let hash = png
        .trim_start_matches("/p/echo/og/")
        .trim_end_matches(".png");
    let embed = format!("/p/echo/embed/{hash}");

    let (code, res, html) = r.call("GET", &embed, None, false, None).await;
    assert_eq!(code, 200, "{html}");
    let csp = res.headers()["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("frame-ancestors 'self'"), "{csp}");
    assert!(!csp.contains("frame-ancestors 'none'"), "{csp}");
    assert!(res.headers().get("x-frame-options").is_none());

    for url in [png.as_str(), "/health"] {
        let (code, res, _) = r.call("GET", url, None, false, None).await;
        assert_eq!(code, 200, "{url}");
        let csp = res.headers()["content-security-policy"].to_str().unwrap();
        assert!(csp.contains("frame-ancestors 'none'"), "{url}: {csp}");
        let xfo = res.headers()["x-frame-options"].to_str().unwrap();
        assert_eq!(xfo, "DENY", "{url}");
    }
}
