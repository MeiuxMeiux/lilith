//! DS-42: a product pack's `[[font]]` woff2 is served same-origin (font/woff2, immutable) and
//! declared in the pack sheet with `@font-face`; only manifest-listed files, else 404; the
//! page CSP keeps `font-src 'self'`.
#![cfg(feature = "content")]

mod rig;
mod skin_page;

use axum::body::Body;
use axum::http::Request;
use rig::{reboot, SHELL_JS, TOML};
use skin_page::{get, head, settings, site_on};
use std::{fs, path::Path};

const FIXTURE: &str = "../../crates/lilith-skin/tests/fixtures/product/nocturne-night";
const WOFF: &[u8] = b"wOF2\0\x01\0\0nocturne-sans";
const DECL: &str = "\n[[font]]\nfamily = \"Nocturne Sans\"\nfile = \"assets/fonts/ns.woff2\"\n\
                    license = \"OFL-1.1\"\n";

fn product() -> rig::Rig {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("lilith.toml"), TOML).unwrap();
    fs::create_dir_all(p.join("dist")).unwrap();
    fs::write(p.join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE);
    let to = p.join("site/skins/nocturne-night");
    fs::create_dir_all(to.join("assets/fonts")).unwrap();
    fs::copy(src.join("tokens.css"), to.join("tokens.css")).unwrap();
    let toml = fs::read_to_string(src.join("skin.toml")).unwrap();
    fs::write(to.join("skin.toml"), format!("{toml}{DECL}")).unwrap();
    fs::write(to.join("assets/fonts/ns.woff2"), WOFF).unwrap();
    fs::write(to.join("assets/notes.txt"), "not a font").unwrap();
    reboot(dir)
}

#[tokio::test]
async fn shipped_font_is_served_and_declared() {
    let r = product();
    let owner = site_on(&r).await;
    let pick = r#"{"default":{"pack":"nocturne-night"},"mode_default":"dark","user_choice":"on"}"#;
    assert_eq!(settings(&r, &owner, pick).await, 200);
    let req = Request::builder().uri("/").body(Body::empty()).unwrap();
    let (_, res, html) = r.send(req).await;
    let csp = res.headers()["content-security-policy"].to_str().unwrap();
    assert!(csp.contains("font-src 'self'"), "{csp}");
    let (_, href) = head(&html);
    let (code, css, _) = get(&r, &href, "").await;
    assert_eq!(code, 200);
    let at = css
        .find("@font-face{font-family:\"Nocturne Sans\"")
        .expect(&css);
    let face = &css[at..at + css[at..].find('}').unwrap()];
    assert!(face.contains("font-display:swap"), "{face}");
    let url = face
        .split("url(\"")
        .nth(1)
        .unwrap()
        .split('"')
        .next()
        .unwrap();
    assert!(
        url.starts_with("/assets/skin/nocturne-night/fonts/ns.woff2?v="),
        "{url}"
    );
    let (code, res, body) = r
        .send(Request::builder().uri(url).body(Body::empty()).unwrap())
        .await;
    assert_eq!(code, 200);
    assert_eq!(res.headers()["content-type"], "font/woff2");
    assert!(res.headers()["cache-control"]
        .to_str()
        .unwrap()
        .contains("immutable"));
    assert_eq!(body.as_bytes(), WOFF);
    for bad in [
        "/assets/skin/nocturne-night/notes.txt",
        "/assets/skin/nocturne-night/ns.woff2",
        "/assets/skin/nocturne-night/fonts/../fonts/ns.woff2",
        "/assets/skin/nocturne-night/fonts%2F..%2Ffonts%2Fns.woff2",
        "/assets/skin/vesper/fonts/ns.woff2",
        "/assets/skin/nobody/fonts/ns.woff2",
    ] {
        assert_eq!(get(&r, bad, "").await.0, 404, "{bad}");
    }
}
