//! DD-42: a product pack's `[art]` images are served same-origin (their image mime,
//! immutable) and named by `--li-art-*` vars in the pack sheet; unlisted files 404.
#![cfg(feature = "content")]

mod rig;
mod skin_page;

use axum::body::Body;
use axum::http::Request;
use rig::{reboot, SHELL_JS, TOML};
use skin_page::{get, head, settings, site_on};
use std::{fs, path::Path};

const FIXTURE: &str = "../../crates/lilith-skin/tests/fixtures/product/nocturne-night";
const WEBP: &[u8] = b"RIFF\0\0\0\0WEBPVP8 night";
const ART: &str = "\n[art]\nheader = \"assets/art/top.webp\"\n";

fn product() -> rig::Rig {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("lilith.toml"), TOML).unwrap();
    fs::create_dir_all(p.join("dist")).unwrap();
    fs::write(p.join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let to = p.join("site/skins/nocturne-night");
    fs::create_dir_all(to.join("assets/art")).unwrap();
    fs::copy(src.join("tokens.css"), to.join("tokens.css")).unwrap();
    let toml = fs::read_to_string(src.join("skin.toml")).unwrap();
    fs::write(to.join("skin.toml"), format!("{toml}{ART}")).unwrap();
    fs::write(to.join("assets/art/top.webp"), WEBP).unwrap();
    fs::write(to.join("assets/art/spare.webp"), WEBP).unwrap();
    reboot(dir)
}

#[tokio::test]
async fn pack_art_is_served_and_named_in_the_sheet() {
    let r = product();
    let owner = site_on(&r).await;
    let pick = r#"{"default":{"pack":"nocturne-night"},"mode_default":"dark","user_choice":"on"}"#;
    assert_eq!(settings(&r, &owner, pick).await, 200);
    let req = Request::builder().uri("/").body(Body::empty()).unwrap();
    let (_, _, html) = r.send(req).await;
    let (_, href) = head(&html);
    let (code, css, _) = get(&r, &href, "").await;
    assert_eq!(code, 200);
    const NEEDLE: &str = "--li-art-header:url(\"";
    let at = css.find(NEEDLE).expect(&css) + NEEDLE.len();
    let url = &css[at..at + css[at..].find('"').unwrap()];
    assert!(
        url.starts_with("/assets/skin/nocturne-night/art/top.webp?v="),
        "{url}"
    );
    let (code, res, body) = r
        .send(Request::builder().uri(url).body(Body::empty()).unwrap())
        .await;
    assert_eq!(code, 200);
    assert_eq!(res.headers()["content-type"], "image/webp");
    let cache = res.headers()["cache-control"].to_str().unwrap();
    assert!(cache.contains("immutable"), "{cache}");
    assert_eq!(body.len(), WEBP.len());
    for bad in [
        "/assets/skin/nocturne-night/art/spare.webp",
        "/assets/skin/nocturne-night/top.webp",
        "/assets/skin/nocturne-night/art/../art/top.webp",
        "/assets/skin/nobody/art/top.webp",
    ] {
        assert_eq!(get(&r, bad, "").await.0, 404, "{bad}");
    }
}
