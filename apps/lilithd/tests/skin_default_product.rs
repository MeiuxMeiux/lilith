//! UI review #9: with no saved skin setting, the public site wears the product's
//! `lilith.toml` skin (not the embedded vesper); a saved admin default still wins.
//! One test: the product default is process-wide (one server per process).
#![cfg(feature = "content")]

mod rig;
mod skin_page;

use rig::{reboot, SHELL_JS, TOML};
use skin_page::{get, head, settings, site_on};
use std::fs;

const PAPER: &str = r#"{"default":{"pack":"paper"},"mode_default":"light","user_choice":"on"}"#;

fn product(skin: &str) -> rig::Rig {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path();
    fs::write(p.join("lilith.toml"), format!("{TOML}skin = \"{skin}\"\n")).unwrap();
    fs::create_dir_all(p.join("dist")).unwrap();
    fs::write(p.join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    reboot(dir)
}

#[tokio::test]
async fn product_skin_is_the_default_until_the_admin_saves_one() {
    let r = product("obsidian-gold");
    let owner = site_on(&r).await;
    let (_, html, _) = get(&r, "/", "").await; // no pages: the themed 404
    let (tag, href) = head(&html);
    assert!(tag.contains("data-skin=\"obsidian-gold\""), "{tag}");
    assert!(href.contains("obsidian-gold"), "{href}");
    assert_eq!(settings(&r, &owner, PAPER).await, 200);
    let (_, saved, _) = get(&r, "/", "").await;
    assert!(head(&saved).0.contains("data-skin=\"paper\""));
}
