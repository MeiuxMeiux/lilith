//! DOGFOOD-02: the public site shows the product title (`title = "Nocturne"`), not the id
//! (`name = "nocturne"`), in the header, footer, og:site_name and JSON-LD WebSite.name; a
//! blank title falls back to the name.
#![cfg(feature = "content")]

use crate::rig;

use std::path::Path;
use std::sync::Arc;

use lilith_plugin_content::portable::fixture::convert;
use lilith_plugin_content::{Portable, RenderCfg};
use rig::{reboot, Rig, SHELL_JS};

/// A product booted on `toml` with the Nocturne fixture imported.
async fn site(toml: &str) -> Rig {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("lilith.toml"), toml).unwrap();
    std::fs::create_dir_all(dir.path().join("dist")).unwrap();
    std::fs::write(dir.path().join("dist/li-admin-shell.js"), SHELL_JS).unwrap();
    let r = reboot(dir);
    let owner = r.step_up(&r.owner());
    let on = Some("{\"enabled\":true}");
    let url = "/admin/api/plugins/content";
    assert_eq!(r.call("PUT", url, Some(&owner), true, on).await.0, 200);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/nocturne");
    let folder = r.dir.path().join("import");
    convert(&fixture, &folder).unwrap();
    let clock: lilith_plugin_content::Clock = Arc::new(|| 1_763_600_000_000);
    let store = r.booted.state.store.clone();
    let port = Portable::new(store, clock, RenderCfg::default());
    assert_eq!(port.import(&folder).unwrap().added.len(), 6);
    r
}

async fn page(r: &Rig) -> String {
    let (code, _, html) = r.call("GET", "/features", None, false, None).await;
    assert_eq!(code, 200, "{html}");
    html.replace("&#x2f;", "/")
}

fn four_spots(html: &str, want: &str) {
    let spots = [
        format!("class=\"li-site-name\" href=\"/\">{want}</a>"),
        format!("<footer class=\"li-site-footer\"><p>{want}</p>"),
        format!("<meta property=\"og:site_name\" content=\"{want}\">"),
        format!("\"@type\":\"WebSite\",\"name\":\"{want}\""),
    ];
    for s in spots {
        assert!(html.contains(&s), "missing {s}: {html}");
    }
}

#[tokio::test]
async fn the_title_names_the_site_in_all_four_spots() {
    let toml = "name = \"nocturne\"\ntitle = \"Nocturne\"\ndata_dir = \"data\"\n";
    let html = page(&site(toml).await).await;
    four_spots(&html, "Nocturne");
    assert!(!html.contains(">nocturne<"), "the id never shows: {html}");
}

#[tokio::test]
async fn a_blank_title_falls_back_to_the_name() {
    let toml = "name = \"nocturne\"\ntitle = \"\"\ndata_dir = \"data\"\n";
    four_spots(&page(&site(toml).await).await, "nocturne");
}
