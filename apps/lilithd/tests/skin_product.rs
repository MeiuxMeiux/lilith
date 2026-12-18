//! DS-07: a product's own skin packs (`<product>/site/skins/<id>/`) load at boot, a bad pack is
//! skipped (never a 500), the product's `skin` picks the page layout, and the admin can make a
//! product pack the default (its sheet carries the layout rules).
#![cfg(feature = "content")]

mod rig;
mod skin_page;

use rig::{reboot, SHELL_JS, TOML};
use skin_page::{get, head, settings, site_on};
use std::{fs, path::Path};

const FIXTURE: &str = "../../crates/lilith-skin/tests/fixtures/product/nocturne-night";

fn copy_pack(skins: &Path, id: &str) {
    let (src, to) = (
        Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE),
        skins.join(id),
    );
    fs::create_dir_all(&to).unwrap();
    fs::copy(src.join("tokens.css"), to.join("tokens.css")).unwrap();
    let toml = fs::read_to_string(src.join("skin.toml")).unwrap();
    fs::write(to.join("skin.toml"), toml.replace("nocturne-night", id)).unwrap();
}

fn product(skin: &str) -> rig::Rig {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("lilith.toml"), format!("{TOML}skin = \"{skin}\"\n")).unwrap();
    fs::create_dir_all(p.join("dist")).unwrap();
    fs::write(p.join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    let skins = p.join("site/skins");
    copy_pack(&skins, "nocturne-night");
    copy_pack(&skins, "vesper"); // id taken by an embedded pack: skipped
    fs::create_dir_all(skins.join("nocturne-broken")).unwrap(); // no skin.toml: skipped
    reboot(dir)
}

#[tokio::test]
async fn product_pack_layout_reaches_the_page_and_bad_packs_never_500() {
    let r = product("nocturne-night");
    let owner = site_on(&r).await;
    let (code, html, _) = get(&r, "/", "").await; // no home page yet: the skin's 404 page
    assert!(code == 200 || code == 404, "{code}");
    let body =
        "<body data-li-header=\"centered\" data-li-hero=\"full-bleed\" data-li-rhythm=\"airy\">";
    assert!(html.contains(body), "{html}");
    let ids: Vec<_> = lilithd::skin::ids().collect();
    assert_eq!(ids.iter().filter(|i| **i == "vesper").count(), 1);
    assert!(ids.contains(&"nocturne-night") && !ids.contains(&"nocturne-broken"));
    let pick = r#"{"default":{"pack":"nocturne-night"},"mode_default":"dark","user_choice":"on"}"#;
    assert_eq!(settings(&r, &owner, pick).await, 200);
    let (_, html, _) = get(&r, "/", "").await;
    let (tag, href) = head(&html);
    assert!(tag.contains("data-skin=\"nocturne-night\""), "{tag}");
    assert!(href.starts_with("/assets/skin-nocturne-night."), "{href}");
    let (code, css, _) = get(&r, &href, "").await;
    assert_eq!(code, 200);
    assert!(
        css.contains("[data-li-hero=\"full-bleed\"] .li-hero"),
        "layout rules in the sheet"
    );
}

#[tokio::test]
async fn an_embedded_skin_keeps_the_plain_template() {
    let r = product("obsidian-gold");
    site_on(&r).await;
    let (code, html, _) = get(&r, "/", "").await;
    assert!(code == 200 || code == 404, "{code}");
    assert!(
        html.contains("<body><") && !html.contains("data-li-header"),
        "{html}"
    );
}
