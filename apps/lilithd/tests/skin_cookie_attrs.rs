//! OH-31: the `<body data-li-*>` layout attributes follow the skin the visitor wears (the
//! `li_skin` cookie), not the product's configured skin the cached page was rendered with.
//! The admin default look keeps the configured layout (DS-07).
#![cfg(feature = "content")]

mod rig;
mod skin_page;

use rig::{reboot, SHELL_JS, TOML};
use skin_page::{get, head, settings, site_on};
use std::{fs, path::Path};

const FIXTURE: &str = "../../crates/lilith-skin/tests/fixtures/product/nocturne-night";
const LAYOUT: &str =
    "<body data-li-header=\"centered\" data-li-hero=\"full-bleed\" data-li-rhythm=\"airy\">";
const CHOICE_ON: &str = r#"{"default":{"pack":"vesper"},"mode_default":"dark","user_choice":"on"}"#;

fn product(skin: &str) -> rig::Rig {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("lilith.toml"), format!("{TOML}skin = \"{skin}\"\n")).unwrap();
    fs::create_dir_all(p.join("dist")).unwrap();
    fs::write(p.join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    let (src, to) = (
        Path::new(env!("CARGO_MANIFEST_DIR")).join(FIXTURE),
        p.join("site/skins/nocturne-night"),
    );
    fs::create_dir_all(&to).unwrap();
    for f in ["tokens.css", "skin.toml"] {
        fs::copy(src.join(f), to.join(f)).unwrap();
    }
    reboot(dir)
}

/// The first `<body ...>` tag of a page.
fn body(html: &str) -> &str {
    let i = html.find("<body").unwrap();
    &html[i..=i + html[i..].find('>').unwrap()]
}

#[tokio::test]
async fn cookie_picked_skin_wears_its_own_layout() {
    // Configured: a plain-layout embedded skin. Picked: the product pack with a layout.
    let r = product("vesper");
    let owner = site_on(&r).await;
    assert_eq!(settings(&r, &owner, CHOICE_ON).await, 200);
    let (_, plain, _) = get(&r, "/", "").await;
    assert_eq!(body(&plain), "<body>");
    let (_, html, _) = get(&r, "/", "li_skin=nocturne-night.dark").await;
    assert!(head(&html).0.contains("data-skin=\"nocturne-night\""));
    assert_eq!(body(&html), LAYOUT);
}

#[tokio::test]
async fn cookie_picked_plain_skin_drops_the_configured_layout() {
    // Configured: the product pack with a layout. Picked: a plain embedded skin.
    let r = product("nocturne-night");
    let owner = site_on(&r).await;
    assert_eq!(settings(&r, &owner, CHOICE_ON).await, 200);
    let (_, default, _) = get(&r, "/", "").await; // the default look keeps the product layout
    assert_eq!(body(&default), LAYOUT);
    let (_, html, _) = get(&r, "/", "li_skin=paper.light").await;
    assert!(head(&html).0.contains("data-skin=\"paper\""));
    assert_eq!(body(&html), "<body>");
    let (_, again, _) = get(&r, "/", "li_skin=nocturne-night.-").await;
    assert_eq!(body(&again), LAYOUT);
}
