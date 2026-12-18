//! A product pack marked `admin = true` dresses the admin page by default while the public
//! site keeps the product's `skin`; a visitor's own pick (the `li_skin` cookie) still wins.
//! Own test binary: the product pack set is read once per process.
#![cfg(feature = "content")]

mod rig;
mod skin_page;

use rig::{reboot, SHELL_JS, TOML};
use skin_page::{get, head, site_on};
use std::{fs, path::Path};

const FIXTURE: &str = "../../crates/lilith-skin/tests/fixtures/product/nocturne-night";

fn product() -> rig::Rig {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("lilith.toml"), format!("{TOML}skin = \"paper\"\n")).unwrap();
    fs::create_dir_all(p.join("dist")).unwrap();
    fs::write(p.join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    let (src, to) = (
        Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE),
        p.join("site/skins/night-desk"),
    );
    fs::create_dir_all(&to).unwrap();
    fs::copy(src.join("tokens.css"), to.join("tokens.css")).unwrap();
    let toml = fs::read_to_string(src.join("skin.toml")).unwrap();
    let toml = format!(
        "admin = true\n{}",
        toml.replace("nocturne-night", "night-desk")
    );
    fs::write(to.join("skin.toml"), toml).unwrap();
    reboot(dir)
}

fn worn(html: &str) -> String {
    let i = html.find("<html").unwrap();
    html[i..i + html[i..].find('>').unwrap()].to_string()
}

#[tokio::test]
async fn the_admin_wears_the_admin_pack_and_the_site_keeps_its_skin() {
    let r = product();
    site_on(&r).await;
    assert_eq!(lilithd::skin::product::admin(), Some("night-desk"));
    let (code, html, _) = get(&r, "/admin", "").await;
    assert_eq!(code, 200);
    let tag = worn(&html);
    assert!(tag.contains("data-skin=\"night-desk\""), "{tag}");
    assert!(
        html.contains("/admin/assets/look-skin-night-desk."),
        "{html}"
    );
    let (_, page, _) = get(&r, "/", "").await;
    let (tag, _) = head(&page);
    assert!(
        !tag.contains("night-desk"),
        "public site keeps its skin: {tag}"
    );
    let (_, html, _) = get(&r, "/admin", "li_skin=velvet.dark").await;
    assert!(
        worn(&html).contains("data-skin=\"velvet\""),
        "a visitor pick wins"
    );
}
