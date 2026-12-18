//! W4-05c: site pages carry an Echo OG card (`og:image` absolute, large-image twitter
//! card) and the card URL serves a PNG. W4-07c: echo disabled = no `og:image` tag
//! (read live, so toggling echo on the same booted site flips the tag).
#![cfg(feature = "content")]

use crate::rig;

use std::path::Path;
use std::sync::Arc;

use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Portable, RenderCfg};
use rig::rig;

#[tokio::test]
async fn pages_carry_an_og_image_only_while_echo_is_enabled() {
    let r = rig();
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne");
    let folder = r.dir.path().join("import");
    convert(&fixture, &folder).unwrap();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let store = r.booted.state.store.clone();
    Portable::new(store, clock, RenderCfg::default())
        .import(&folder)
        .unwrap();

    let tag = "<meta property=\"og:image\" content=\"";
    let (code, _, html) = r.call("GET", "/", None, false, None).await;
    assert_eq!(code, 200, "{html}");
    assert!(!html.contains(tag), "echo disabled: no og:image");

    r.booted.state.plugins.enable("echo").unwrap();
    let (code, _, html) = r.call("GET", "/", None, false, None).await;
    assert_eq!(code, 200, "{html}");
    let at = html.find(tag).expect("og:image on the page") + tag.len();
    let img = &html[at..at + html[at..].find('"').unwrap()];
    assert!(
        img.starts_with("http://localhost/p/echo/og/") && img.ends_with(".png"),
        "{img}"
    );
    assert!(html.contains("<meta name=\"twitter:card\" content=\"summary_large_image\">"));

    let path = img.trim_start_matches("http://localhost");
    let (code, res, _) = r.call("GET", path, None, false, None).await;
    let ct = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok());
    assert_eq!((code, ct), (200, Some("image/png")), "{path}");

    r.booted.state.plugins.disable("echo").unwrap();
    let (_, _, html) = r.call("GET", "/", None, false, None).await;
    assert!(!html.contains(tag), "disabled again: tag gone");
    assert_eq!(r.call("GET", path, None, false, None).await.0, 404);
}
